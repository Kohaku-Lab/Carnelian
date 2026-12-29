"""Ints and floats of many sizes. None of those that something is divided by is 0."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Two ints and two floats."""
    floats = ["-2.5", "0.1", "1e-07", "12345.678", "-1000000000000.0"]
    ints = [["-900", "-7", "0", "3", "999"], ["-1000000000", "-3", "1", "4", "1000000000"]]
    return [";".join(one) for one in product(*ints, ["0.0", *floats], floats)]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    a, b, x, y = line.split(";")
    return program.answer(int(a), int(b), float(x), float(y))
