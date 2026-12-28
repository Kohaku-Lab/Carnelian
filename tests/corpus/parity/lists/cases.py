"""Lists of small numbers, and places in them from far before to far behind."""

import struct
from random import Random
from types import SimpleNamespace

LETTERS = "aZ0é名"


def line(random: Random) -> str:
    """Numbers, a start, an end, a place that is there, whether to reverse, and a float."""
    numbers = [random.randint(-5, 5) for _ in range(random.randint(1, random.choice([8, 60])))]
    place = random.randint(-len(numbers), len(numbers) - 1)
    ends = [random.randint(-70, 70), random.randint(-11, 11)]
    rest = [*ends, place, random.randint(0, 1), random.uniform(-1e6, 1e6)]
    return " ".join([",".join(map(str, numbers)), *map(str, rest)])


def answer(program: SimpleNamespace, line: str) -> str:
    """What the program gives for a line, when Python runs it."""
    numbers, start, end, place, reverse, number = line.split()
    numbers = [int(one) for one in numbers.split(",")]
    pairs = [program.Pair(key, f"{LETTERS[key % 5]}{at % 3}") for at, key in enumerate(numbers)]

    mean = program.mean(float(number), int(start))
    given = [
        ",".join(map(str, program.part(numbers, int(start), int(end)))),
        str(program.item(numbers, int(place))),
        ",".join(program.ordered(pairs, reverse == "1")),
        ",".join(program.names(pairs)),
        struct.pack(">d", mean).hex(),
    ]
    return " ".join(given)
