"""A list under several names."""

from itertools import product
from types import SimpleNamespace


def lines() -> list[str]:
    """Every list of one to three of these numbers."""
    return [
        ",".join(map(str, numbers))
        for count in range(1, 4)
        for numbers in product([-2, 0, 3], repeat=count)
    ]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers = [int(one) for one in line.split(",")]
    given = [
        program.two_names(numbers),
        program.then_a_new_value(numbers),
        program.then_another_source(numbers),
        program.part_of_an_object(numbers),
        program.hidden_by_an_item(numbers),
        program.three_names(numbers),
    ]
    return " ".join(map(str, given))
