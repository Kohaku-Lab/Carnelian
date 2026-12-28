"""Texts with quotes and characters that nobody can see, given as numbers."""

from random import Random
from types import SimpleNamespace

SOME = "ab,,'\"\\\n\t\r\0\x7f\x85\xa0\xad\u0301\u200b\u2028\u3000\ufeff\ue000名é{}😀\U000e0001"


def line(random: Random) -> str:
    """The characters of a text and a number."""
    text = [str(ord(random.choice(SOME))) for _ in range(random.randint(0, 6))]
    return f"{' '.join(text)};{random.randint(-9, 9)}"


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    text, number = line.split(";")
    return program.answer("".join(chr(int(one)) for one in text.split()), int(number))
