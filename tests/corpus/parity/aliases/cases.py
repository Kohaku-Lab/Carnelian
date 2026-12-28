"""A list under several names."""

from random import Random
from types import SimpleNamespace


def line(random: Random) -> str:
    """Numbers."""
    return ",".join(str(random.randint(-9, 9)) for _ in range(random.randint(1, 6)))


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
