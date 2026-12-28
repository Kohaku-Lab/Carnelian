"""A few numbers, a text, and where to count from and to."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """Numbers, a text, and three numbers of which the last is not 0."""
    numbers = ",".join(str(random.randint(-5, 9)) for _ in range(random.randint(0, 6)))
    text = "".join(random.choice("ab") for _ in range(random.randint(0, 6)))
    ends = [random.randint(-9, 12), random.randint(-9, 12), random.choice([-3, -1, 1, 2])]
    return ";".join([numbers, text, *map(str, ends)])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text, a, b, step = line.split(";")
    numbers = [int(one) for one in numbers.split(",") if one]
    return program.answer(numbers, text, int(a), int(b), int(step))
