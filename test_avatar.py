import json
import os
import threading
import socket
import struct
import tempfile
import unittest
import wave
from pathlib import Path

from gestos import Gestures
from motion_brain import MotionBrain
from voz import LipTrack, Lips, play


class AvatarTest(unittest.TestCase):
    def setUp(self):
        folder = tempfile.TemporaryDirectory()
        self.addCleanup(folder.cleanup)
        self.path = Path(folder.name) / 'prueba.sock'
        self.receiver = socket.socket(socket.AF_UNIX, socket.SOCK_DGRAM)
        self.addCleanup(self.receiver.close)
        self.receiver.bind(str(self.path))
        self.receiver.settimeout(1.0)

    def read_state(self, name, *, opening=None):
        for _ in range(20):
            frame = json.loads(self.receiver.recv(1024))
            if frame["state"] == name and (opening is None or frame["mouth_open"] == opening):
                return frame
        self.fail(f"Estado ausente: {name}")

    def test_single_writer_and_cleanup(self):
        def tts(text, path, model, voice):
            self.assertEqual(self.read_state("pensando")["mouth_open"], 0)
            path.touch()

        def player(path, emit):
            emit(Lips(0.75, 0.4, 0.1))
            self.assertEqual(self.read_state("hablando", opening=0.75)["mouth_open"], 0.75)
            raise RuntimeError("salida desconectada")

        with MotionBrain(path=self.path, tts=tts, player=player) as brain:
            with self.assertRaisesRegex(RuntimeError, "activo"):
                MotionBrain(path=self.path)
            brain.handle({"estado": "escuchando"})
            self.read_state("escuchando")
            with self.assertRaises(ValueError):
                brain.handle({"texto": "Hola", "intencion": "inventada"})
            with self.assertRaisesRegex(RuntimeError, "desconectada"):
                brain.handle({"texto": "Hola", "intencion": "duda"})
            self.assertEqual(self.read_state("reposo")["mouth_open"], 0)
        self.assertEqual(self.read_state("idle")["visibility"], 0)

    @unittest.skipUnless(os.getenv("ROSTRO_TEST_TTS"), "Requiere el modelo español de ptts")
    def test_spanish_playback(self):
        captured = []
        finished = threading.Event()

        def listen():
            self.receiver.settimeout(.1)
            while not finished.is_set():
                try:
                    captured.append(json.loads(self.receiver.recv(1024)))
                except TimeoutError:
                    continue
                if captured[-1]["state"] == "reposo":
                    return

        receiver = threading.Thread(target=listen)
        receiver.start()
        try:
            with MotionBrain(path=self.path, player=lambda p, emit: play(p, emit, sink="fakesink")) as brain:
                brain.handle({"texto": "Hola, ¿cómo estás? Te estaba esperando.", "intencion": "curiosidad"})
                receiver.join(1)
        finally:
            finished.set()
            receiver.join()
        speech = [f for f in captured if f["state"] == "hablando"]
        self.assertGreater(len(speech), 60)
        self.assertGreater(max(f["mouth_open"] for f in speech), .5)
        self.assertGreater(max(f["roll"] for f in speech), .12)
        self.assertEqual(captured[-1]["state"], "reposo")
        self.assertEqual(captured[-1]["mouth_open"], 0)

    def test_same_voice_different_gestures(self):
        def expression(intent):
            gestures = Gestures()
            for n in range(90):
                pose = gestures.frame(n/60, 1/60, "hablando", intent, Lips(.4, .3))
            return pose
        curious, doubtful, happy = map(expression, ("curiosidad", "duda", "entusiasmo"))
        self.assertGreater(curious["roll"], .12)
        self.assertLess(doubtful["roll"], -.15)
        self.assertGreater(happy["smile"], .7)
        self.assertEqual(curious["mouth_open"], doubtful["mouth_open"])

    def test_audio_clock_and_silence(self):
        # La voz está únicamente en el canal derecho, con una pausa a cada lado.
        path = self.path.with_suffix(".wav")
        with wave.open(str(path), "wb") as wav:
            wav.setparams((2, 2, 22050, 0, "NONE", ""))
            for value in (0, 4200, 0):
                wav.writeframes(struct.pack("<hhhh", 0, value, 0, -value) * 2205)
        track = LipTrack(path)
        self.assertEqual(track.at(0), Lips())
        self.assertGreater(track.at(.25).opening, 0.5)
        self.assertEqual(track.at(.5), Lips())
        self.assertEqual(track.at(track.duration), Lips())
        frames = []
        play(path, frames.append, sink="fakesink")
        self.assertTrue(any(frame.opening > .5 for frame in frames))
        self.assertEqual(frames[-1], Lips())
