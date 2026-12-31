"""Conversación en memoria. llama.cpp se ejecuta solo durante la sesión del avatar."""
from contextlib import closing
import http.client
import json
import os
from pathlib import Path
import re
import shutil
import socket
import subprocess
import tempfile
import time

from gestos import INTENTIONS

DEFAULT_PATH = next((Path.home() / "models/lmstudio-community").glob(
    "Ministral*3B*Instruct*/*Instruct*Q4_K_M.gguf"
), None)
PROMPT = """Respondé en español en una o dos frases cortas (hasta 30 palabras). Sos un avatar,
tu interlocutor es el usuario. Respondé primero a su pregunta concreta con los datos que te dio
en los turnos anteriores. Si falta un dato, pedilo. No inventes nombres, hechos o experiencias.
Devolvé JSON con texto pronunciable, sin asteriscos ni acotaciones, e intencion. Elegí la actitud
de tu propia respuesta: neutral (informar), curiosidad (preguntar), duda (incertidumbre),
entusiasmo (celebrar), orgullo (logro propio), confusion (no entender), nervios (inquietud),
cariño (afecto), enojo (indignación), tristeza (pérdida)."""
SCHEMA = {
    "type": "object",
    "properties": {
        "intencion": {"type": "string", "enum": list(INTENTIONS)},
        "texto": {"type": "string", "minLength": 1, "maxLength": 280},
    },
    "required": ["intencion", "texto"],
    "additionalProperties": False,
}


class LocalConnection(http.client.HTTPConnection):
    def __init__(self, path, timeout):
        super().__init__("localhost", timeout=timeout)
        self.path = path

    def connect(self):
        self.sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        self.sock.settimeout(self.timeout)
        self.sock.connect(self.path)


class LocalModel:
    """El modelo se puede reemplazar por cualquier objeto con reply(messages)."""

    def __init__(self, model=None):
        path = model or os.getenv("ROSTRO_MODELO") or DEFAULT_PATH
        if not path:
            raise RuntimeError("Indicá un GGUF local con ROSTRO_MODELO.")
        self.model = Path(path).expanduser()

    def _request(self, endpoint, data=None):
        with closing(LocalConnection(self.path, 45 if data else 1)) as conn:
            body = json.dumps(data).encode() if data else None
            conn.request("POST" if data else "GET", endpoint, body, {"Content-Type": "application/json"})
            response = conn.getresponse()
            if response.status == 503 and data is None:
                response.read()
                return False
            if response.status != 200:
                raise RuntimeError(f"El modelo local devolvió HTTP {response.status}.")
            return json.loads(response.read())

    def __enter__(self):
        if not self.model.is_file():
            raise RuntimeError(f"Falta el modelo {self.model}. Indicá un archivo GGUF con ROSTRO_MODELO.")
        server = shutil.which("llama-server") or str(Path.home()/".local/bin/llama-server")
        self.folder = tempfile.TemporaryDirectory(prefix="rostro-ia-", dir="/tmp")
        self.path = self.folder.name + "/modelo.sock"
        self.process = None
        try:
            self.process = subprocess.Popen([
                server, "-m", str(self.model), "--host", self.path, "--offline", "--no-webui",
                "-c", "4096", "-np", "1", "-t", "6", "-ngl", "0", "--no-warmup",
            ], stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
            deadline = time.monotonic() + 60
            while time.monotonic() < deadline:
                if self.process.poll() is not None:
                    raise RuntimeError(f"llama-server no pudo abrir {self.model.name} (código {self.process.returncode}).")
                try:
                    if self._request("/health"):
                        return self
                except (FileNotFoundError, ConnectionRefusedError, TimeoutError):
                    pass
                time.sleep(0.4)
            raise RuntimeError("El modelo local tardó más de 60 segundos en iniciar.")
        except BaseException:
            self.close()
            raise

    def close(self):
        if self.process and self.process.poll() is None:
            self.process.terminate()
            try:
                self.process.wait(4)
            except subprocess.TimeoutExpired:
                self.process.kill()
                self.process.wait()
        self.folder.cleanup()

    def __exit__(self, *_):
        self.close()

    def reply(self, messages, *, plain=False):
        try:
            data = self._request("/v1/chat/completions", {
                "messages": messages,
                "max_tokens": 150,
                "temperature": 0.25,
                **({} if plain else {"response_format": {"type": "json_schema", "json_schema": {
                    "name": "turno", "strict": True, "schema": SCHEMA,
                }}}),
            })
            content = data["choices"][0]["message"]["content"]
            return content if plain else json.loads(content)
        except (KeyError, TypeError, IndexError, ValueError, http.client.HTTPException) as exc:
            raise RuntimeError("La IA local devolvió un turno incompleto.") from exc


class Conversation:
    def __init__(self, model):
        self.model = model
        self.history = []

    def answer(self, text, brain):
        if not isinstance(text, str) or not text.strip() or len(text) > 500:
            raise ValueError("Escribí entre 1 y 500 caracteres.")
        question = {"role": "user", "content": text.strip()}
        brain.set_state("pensando")
        try:
            event = self.model.reply([{"role": "system", "content": PROMPT}, *self.history, question])
            if not isinstance(event, dict) or set(event) != {"texto", "intencion"}:
                raise ValueError("La respuesta debe tener texto e intención.")
            phrase = event["texto"]
            if not isinstance(phrase, str) or not phrase.strip() or len(phrase) > 280:
                raise ValueError("La IA produjo una frase vacía o demasiado larga.")
            if not isinstance(event["intencion"], str) or event["intencion"] not in INTENTIONS:
                raise ValueError("La IA eligió una intención desconocida.")
            phrase = re.sub(r"[*#_`]+", "", phrase).strip()
            if not phrase:
                raise ValueError("La respuesta estaba vacía después de quitar el formato.")
            event["texto"] = phrase
            print(f"Avatar ({event['intencion']}) · {phrase}", flush=True)
            brain.handle(event)
            self.history.extend([question, {"role": "assistant", "content": phrase}])
            self.history = self.history[-6:]
        finally:
            brain.set_state("escuchando")


def chat(brain, args):
    brain.set_state("pensando")
    print("Cargando IA local…", flush=True)
    with LocalModel() as model:
        conversation = Conversation(model)
        brain.set_state("escuchando")
        if args == ["demo"]:
            for question in ["¡Hola! Soy Dani y acabo de terminar mi primer robot. ¡Celebralo conmigo!",
                             "¿Cómo me llamo y qué construí? Después preguntame algo sobre mi proyecto."]:
                print(f"Vos · {question}", flush=True)
                conversation.answer(question, brain)
                brain.wait(1.0)
        elif args:
            conversation.answer(" ".join(args), brain)
            brain.wait(1.4)
        else:
            print("Escribí un mensaje y Enter. /nuevo borra la charla y /salir termina.")
            while True:
                try:
                    line = input("Vos > ").strip()
                except EOFError:
                    break
                if line == "/salir":
                    break
                if line == "/nuevo":
                    conversation.history.clear()
                    print("Conversación nueva.")
                elif line:
                    try:
                        conversation.answer(line, brain)
                    except ValueError as error:
                        print(error)
