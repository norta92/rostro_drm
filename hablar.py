"""Entrada compatible para hablar desde la terminal o desde Python."""
from motion_brain import MotionBrain, main
from voz import DEFAULT_MODEL


def speak(text, model=DEFAULT_MODEL, voice=None, *, intention="neutral"):
    with MotionBrain() as brain:
        brain.speak(text, model, voice, intention=intention)


if __name__ == "__main__":
    raise SystemExit(main())
