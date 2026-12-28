"""Ints and floats of many sizes. None of those that something is divided by is 0."""

from random import Random
from types import SimpleNamespace


def number(random: Random) -> float:
    """A float, often a short one."""
    size = 10.0 ** random.randint(-7, 12)
    return random.choice(
        [random.uniform(-size, size), random.randint(-9, 9) / 2, round(random.uniform(-99, 99), 2)]
    )


def line(random: Random) -> str:
    """Two ints and two floats."""
    a = random.choice([random.randint(-9, 9), random.randint(-900, 900), random.randint(-999, 999)])
    b = random.choice([random.randint(-9, 9), random.randint(-(10**9), 10**9)]) or 4
    return ";".join([str(a), str(b), repr(number(random)), repr(number(random) or 2.5)])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    a, b, x, y = line.split(";")
    return program.answer(int(a), int(b), float(x), float(y))
