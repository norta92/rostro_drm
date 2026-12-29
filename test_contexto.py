import json
import unittest
from unittest.mock import Mock

from gestos import Gestures, INTENTIONS
from ia_local import Conversation
from voz import Lips


class ContextTests(unittest.TestCase):
    def test_look_precedes_tilt(self):
        face = Gestures()
        first = face.frame(10, 1/60, "pensando", "confusion")
        for i in range(1, 60):
            late = face.frame(10+i/60, 1/60, "pensando", "confusion")
        self.assertGreater(first["gaze_x"], 0.15)
        self.assertLess(abs(first["roll"]), 0.01)
        self.assertLess(late["roll"], -0.12)
        self.assertLess(late["brow"], 0)

    def test_voice_is_independent_and_blinks_recover(self):
        for intention in INTENTIONS:
            with self.subTest(intention=intention):
                face = Gestures()
                face.prepare("¿Yo?")
                frames = [face.frame(n/60, 1/60, "hablando", intention, Lips(.6,.2))
                          for n in range(200)]
                self.assertTrue(all(f["mouth_open"] == .6 for f in frames))
                self.assertGreater(max(f["blink"] for f in frames), .9)
                self.assertEqual(frames[-1]["blink"], 0)
                self.assertLess(max(abs(f["roll"]) for f in frames), .5)
                self.assertLessEqual(max(len(json.dumps(f).encode()) for f in frames), 1024)

    def test_negation_uses_text_not_volume(self):
        def yaw_for(text):
            face = Gestures()
            face.prepare(text)
            return [face.frame(n/60, 1/60, "hablando", "neutral", Lips(.5,.3))["yaw"]
                    for n in range(80)]
        self.assertGreater(max(yaw_for("No, gracias.")), max(yaw_for("Nos vemos.")) + .03)

    def test_history_is_bounded_and_only_valid_events_reach_the_face(self):
        brain, model = Mock(), Mock()
        chat = Conversation(model)
        model.reply.return_value = {"texto": "¡Hola, **Dani**!", "intencion": "cariño"}
        chat.answer("Soy Dani.", brain)
        brain.handle.assert_called_once_with({"texto":"¡Hola, Dani!", "intencion":"cariño"})
        for i in range(4):
            chat.answer(f"Turno {i}", brain)
        self.assertEqual(len(chat.history), 6)
        self.assertEqual(chat.history[0]["content"], "Turno 1")
        model.reply.return_value = {"texto": "Hola", "intencion": "inventada"}
        with self.assertRaises(ValueError):
            chat.answer("Prueba", brain)
        self.assertEqual(brain.handle.call_count, 5)
        brain.set_state.assert_called_with("escuchando")
        self.assertEqual(chat.history[-2]["content"], "Turno 3")
