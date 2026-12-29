"""A few numbers, a text, and where to count from and to."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Numbers, a text, and three numbers of which the last is not 0."""
    numbers = ["", "0", "-5,9,3", "2,2,-1,0,7,4"]
    ends = ["-9", "0", "3", "12"]
    every = product(numbers, ["", "a", "abba"], ends, ends, ["-3", "-1", "1", "2"])
    return [";".join(one) for one in every]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text, a, b, step = line.split(";")
    numbers = [int(one) for one in numbers.split(",") if one]
    return program.answer(numbers, text, int(a), int(b), int(step))
