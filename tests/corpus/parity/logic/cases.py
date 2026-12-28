"""Small numbers, and texts of a few letters, so that many of them are equal or empty."""

from random import Random
from types import SimpleNamespace

FLOATS = ["0.0", "-0.0", "0.5", "1.0", "2.0", "-1.5", "nan", "inf", "-inf"]
LARGE = [2**53, 2**53 + 1, 2**63 - 1, -(2**63)]


def line(random: Random) -> str:
    """Three ints, a float, a text and numbers."""
    ints = [random.choice([random.randint(-2, 4), random.choice(LARGE)]) for _ in range(3)]
    number = random.choice([random.choice(FLOATS), str(float(random.choice(LARGE)))])
    text = "".join(random.choice("ab") for _ in range(random.randint(0, 2)))
    numbers = [str(random.randint(0, 5)) for _ in range(random.randint(0, 4))]
    return ";".join([*map(str, ints), number, text, ",".join(numbers)])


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
