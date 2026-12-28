"""Numbers, and a text of a few short words."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """Numbers and words."""
    numbers = ",".join(str(random.randint(0, 5)) for _ in range(random.randint(0, 6)))
    words = ["".join(random.choice("ab") for _ in range(random.randint(1, 3))) for _ in range(8)]
    return ";".join([numbers, " ".join(words[: random.randint(0, 8)])])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text = line.split(";")
    return program.answer([int(one) for one in numbers.split(",") if one], text)
