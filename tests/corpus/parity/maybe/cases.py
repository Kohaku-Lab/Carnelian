"""Short lists of numbers, with a name that may be one of the users."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """Some numbers and a name."""
    numbers = [str(random.randint(-4, 9)) for _ in range(random.randint(0, 7))]
    return f"{' '.join(numbers)};{random.choice(['ann', 'bob', 'eve', 'a', ''])}"


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text = line.split(";")
    return program.answer([int(one) for one in numbers.split()], text)
