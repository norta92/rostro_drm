"""Adaptador local de audio para el supervisor Rust. Una línea JSON por evento."""
import json
from contextlib import ExitStack, contextmanager, nullcontext
import os
from pathlib import Path
import selectors
import subprocess
import sys
import tempfile
import threading
import time
import traceback

from vosk import Model, KaldiRecognizer, SetLogLevel
from ia_local import LocalModel
from voz import synthesize, play

PROMPT = "Respondé en español en una o dos frases breves de hasta 30 palabras. Solo texto pronunciable. Evitá repetir tu nombre."
RATE = 16000


def emit(session, **event):
    print(json.dumps(dict(session=session, **event)), flush=True)


class Playback:
    """Un turno interrumpido pierde inmediatamente el derecho a reproducir."""
    def __init__(self, model):
        self.model = model
        self.history = []
        self.cancel = threading.Event()
        self.generation = threading.Lock()

    def stop(self):
        self.cancel.set()

    def ask(self, session, turn, question):
        self.stop()
        self.cancel = threading.Event()
        thread = threading.Thread(target=self.answer,
                                       args=(session, turn, question, self.cancel), daemon=True)
        thread.start()

    def answer(self, session, turn, question, cancel):
        try:
            with self.generation:
                if cancel.is_set():
                    return
                user = {"role": "user", "content": question}
                messages = [{"role": "system", "content": PROMPT}, *self.history, user]
                text = self.model.reply(messages, plain=True).translate(
                    str.maketrans("", "", "*#_`")).strip()
                if not text or cancel.is_set():
                    return
                text = text[:400]
                with tempfile.TemporaryDirectory(prefix="eva-") as folder:
                    wav = Path(folder) / "voz.wav"
                    synthesize(text, wav)
                    if cancel.is_set():
                        return
                    emit(session, turn=turn, speech=text)
                    def frame(lips):
                        if cancel.is_set():
                            raise InterruptedError
                        emit(session, turn=turn, lips=lips)
                    play(wav, frame, cancelled=cancel.is_set)
                    if not cancel.is_set():
                        self.history = [*self.history, user, {"role":"assistant", "content":text}][-6:]
        except InterruptedError:
            pass
        except Exception:
            traceback.print_exc(file=sys.stderr)
        finally:
            if not cancel.is_set():
                emit(session, turn=turn, done=True)


def route_usb(phone, sink):
    # PipeWire puede ignorar PULSE_SINK en SDL. Identificá sólo nuestro scrcpy.
    deadline = time.monotonic() + 15
    while time.monotonic() < deadline:
        if phone.poll() is not None:
            raise RuntimeError("Desbloqueá el Android y autorizá la depuración USB.")
        streams = json.loads(subprocess.check_output(
            ["pactl", "-f", "json", "list", "sink-inputs"], timeout=3))
        for stream in streams:
            if stream["properties"].get("application.process.id") == str(phone.pid):
                subprocess.run(["pactl", "move-sink-input", str(stream["index"]), sink],
                               timeout=3, check=True)
                return
        time.sleep(0.2)
    raise RuntimeError("El celular no inició la captura de audio por USB.")


@contextmanager
def microphone():
    """El monitor privado evita reproducir el micrófono en los parlantes."""
    if "--cel" not in sys.argv:
        yield None
        return
    sink = f"eva_usb_{os.getpid()}"
    module = subprocess.check_output(
        ["pactl", "load-module", "module-null-sink", f"sink_name={sink}",
         "sink_properties=device.description=EvaUSB"], text=True).strip()
    try:
        env = dict(os.environ, SDL_AUDIO_DRIVER="pulseaudio", SDL_VIDEO_DRIVER="dummy", PULSE_SINK=sink)
        with subprocess.Popen(
            ["scrcpy", "--select-usb", "--no-video", "--no-window", "--no-control",
             "--audio-source=mic", "--require-audio", "--audio-codec=raw"],
            env=env, stdin=subprocess.DEVNULL, stdout=sys.stderr) as phone:
            try:
                route_usb(phone, sink)
                yield phone
            finally:
                if phone.poll() is None:
                    phone.terminate()
    finally:
        subprocess.run(["pactl", "unload-module", module], check=True)


def listen(model, voice):
    with selectors.DefaultSelector() as poll, ExitStack() as capture:
        poll.register(sys.stdin, selectors.EVENT_READ)
        phone = None
        mic = None
        pending = b""
        try:
            while True:
                if phone and phone.poll() is not None:
                    raise RuntimeError("Revisá el cable USB y la autorización de depuración en el celular.")
                for key, _ in poll.select(0.25 if phone else None):
                    if key.fileobj is sys.stdin:
                        chunk = os.read(0, 16384)
                        if not chunk:
                            return
                        pending += chunk
                        while b"\n" in pending:
                            line, pending = pending.split(b"\n", 1)
                            cmd = json.loads(line)
                            if "active" in cmd:
                                voice.stop()
                                if mic:
                                    poll.unregister(mic.stdout)
                                    mic.kill()
                                    mic.wait()
                                    mic.stdout.close()
                                    mic = None
                                capture.close()
                                phone = None
                                if cmd["active"]:
                                    phone = capture.enter_context(microphone())
                                    session = cmd["session"]
                                    rec = KaldiRecognizer(model, RATE)
                                    previous = ""
                                    mic = subprocess.Popen(
                                        ["parec", *([f"--device=eva_usb_{os.getpid()}.monitor"] if phone else []),
                                         "--raw", "--format=s16le", "--channels=1",
                                         "--rate=16000", "--latency-msec=50"],
                                        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, bufsize=0)
                                    poll.register(mic.stdout, selectors.EVENT_READ)
                            elif "ask" in cmd:
                                if voice.model is None:
                                    emit(session, turn=cmd["turn"], done=True)
                                else:
                                    voice.ask(session, cmd["turn"], cmd["ask"])
                            elif "stop" in cmd:
                                voice.stop()
                    elif mic and key.fileobj is mic.stdout:
                        samples = os.read(mic.stdout.fileno(), 3200)
                        if not samples:
                            raise RuntimeError("Se cerró el micrófono de Eva")
                        final = bool(rec.AcceptWaveform(samples))
                        if final:
                            text = json.loads(rec.Result())["text"]
                        else:
                            text = json.loads(rec.PartialResult())["partial"]
                        if text and (final or text != previous):
                            emit(session, text=text, final_text=final)
                        previous = "" if final else text
        finally:
            voice.stop()
            if mic:
                mic.kill()
                mic.wait()


if __name__ == "__main__":
    SetLogLevel(-1)
    spanish = Model(str(Path(".eva/vosk-model-small-es-0.42").resolve()))
    conversation = nullcontext() if "--solo-gestos" in sys.argv else LocalModel()
    with conversation as local:
        listen(spanish, Playback(local))
