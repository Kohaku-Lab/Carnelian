"""Numbers, and a text of a few short words."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Numbers with every text of up to three of these words."""
    return [
        f"{numbers};{' '.join(words)}"
        for numbers in ["", "0", "3,3", "5,0,5,1"]
        for count in range(4)
        for words in product(["a", "ab", "b"], repeat=count)
    ]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text = line.split(";")
    return program.answer([int(one) for one in numbers.split(",") if one], text)
