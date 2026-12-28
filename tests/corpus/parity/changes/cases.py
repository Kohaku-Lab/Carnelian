"""Things that are put into a shop, and sold when the number is below 0."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """Numbers, a letter for each, and one more number."""
    count = random.randint(0, 9)
    numbers = ",".join(str(random.randint(-4, 6)) for _ in range(count))
    names = "".join(random.choice("abc") for _ in range(count))
    return ";".join([numbers, names, str(random.randint(-3, 3))])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, names, by = line.split(";")
    return program.answer([int(one) for one in numbers.split(",") if one], names, int(by))
