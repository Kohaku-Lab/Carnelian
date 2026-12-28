"""Texts with space and commas, some of their letters outside of ASCII."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """A text and a number."""
    text = "".join(random.choice("aBé名  ,") for _ in range(random.randint(0, 9)))
    return f"{text};{random.randint(-1, 4)}"


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    text, number = line.split(";")
    return program.answer(text, int(number))
