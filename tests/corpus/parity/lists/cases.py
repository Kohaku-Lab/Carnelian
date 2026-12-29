"""Lists of small numbers, and places in them from far before to far behind."""

import struct
from itertools import product
from types import SimpleNamespace

LETTERS = "aZ0é名"


def lines() -> list[str]:
    """Numbers, a start, an end, a place that is there, whether to reverse, and a float.

    Rust puts up to 20 items in order in another way than more of them."""
    found = []
    for count in [1, 2, 7, 45]:
        numbers = ",".join(str(at * 7 % 11 - 5) for at in range(count))
        places = {-count, -1, 0, count - 1}
        every = product([-70, -3, 0, 2, 70], [-11, -1, 0, 3, 11], sorted(places), [0, 1])
        for at, one in enumerate(every):
            number = [0.1, -1e6 / 3, 123456.789][at % 3]
            found.append(" ".join([numbers, *map(str, one), str(number)]))
    return found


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
