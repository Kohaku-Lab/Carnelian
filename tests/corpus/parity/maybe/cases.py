"""Short lists of numbers, with a name that may be one of the users."""

from types import SimpleNamespace


def lines() -> list[str]:
    """Some numbers and a name."""
    numbers = ["", "0", "-4", "3 9", "9 -1 3", "1 1 2 -4 8 0 5"]
    return [f"{one};{name}" for one in numbers for name in ["ann", "bob", "eve", "a", ""]]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, text = line.split(";")
    return program.answer([int(one) for one in numbers.split()], text)
