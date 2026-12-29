"""Things that are put into a shop, and sold when the number is below 0."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Up to three numbers, a letter for each, and one more number."""
    return [
        ";".join([",".join(map(str, numbers)), names[:count], str(by)])
        for count in range(4)
        for numbers in product([-3, 0, 4], repeat=count)
        for names in ["abc", "aab", "aaa"]
        for by in [-1, 0, 2]
    ]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, names, by = line.split(";")
    return program.answer([int(one) for one in numbers.split(",") if one], names, int(by))
