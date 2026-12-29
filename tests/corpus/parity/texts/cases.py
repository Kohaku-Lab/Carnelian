"""Texts with space and commas, some of their letters outside of ASCII."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Every text of up to four of these letters, and a number."""
    texts = ["".join(text) for count in range(5) for text in product("Bé ,", repeat=count)]
    return [f"{text};{at % 6 - 1}" for at, text in enumerate([*texts, "aBé名  ,x", ",,名 "])]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    text, number = line.split(";")
    return program.answer(text, int(number))
