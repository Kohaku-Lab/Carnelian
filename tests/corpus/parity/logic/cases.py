"""Small numbers, and texts of a few letters, so that many of them are equal or empty."""

from itertools import product
from types import SimpleNamespace

FLOATS = ["0.0", "-0.0", "0.5", "1.0", "2.0", "-1.5", "nan", "inf", "-inf"]
LARGE = [2**53, 2**53 + 1, 2**63 - 1, -(2**63)]


def lines() -> list[str]:
    """Three ints, a float, a text and numbers: every pair of ints with every float."""
    ints = [-1, 0, 3, *LARGE]
    every = product(ints, ints, [*FLOATS, str(float(2**53))])
    return [
        ";".join(
            [str(a), str(b), str(at % 4), x, ["", "a", "ab"][at % 3], ["", "0", "3,1"][at % 5 % 3]]
        )
        for at, (a, b, x) in enumerate(every)
    ]


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    a, b, c, x, text, numbers = line.split(";")
    a, b, c, x = int(a), int(b), int(c), float(x)
    numbers = [int(one) for one in numbers.split(",") if one]
    given = [
        program.ordered(a, b, x),
        program.chained(a, b, c),
        [int(one) for one in program.either(a, b, text)],
        [bool(one) for one in program.true(a, x, text, numbers)],
        program.chosen(a, b, text),
        program.found(a, text, numbers),
        program.kept(numbers, a),
    ]
    return " ".join(map(str, given)).replace("True", "true").replace("False", "false")
