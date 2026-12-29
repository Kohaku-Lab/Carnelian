"""Random functions that fill lists and objects in loops, put them away, and go on with new ones, or
forget to."""

from random import Random

# What a line can do, with `{n}` for a number. The first ones come more often.
PAIRS = [
    ["rows.append(row)", "row = []"],
    ["rows.append(row)", "row = [{n}]"],
    ["book.append(rows)", "rows = []"],
    ["boxes.append(box)", "box = Box()"],
    ["rows.append(box.one)", "box.one = []"],
    ["box.rows.append(row)", "row = [{n}]"],
    ["old = row", "row = []"],
    ["rows.append(row)", "row = clone(row)"],
]
LINES = [
    "row.append({n})",
    "row.append({n})",
    "box.one.append({n})",
    "rows.append(row)",
    "row = []",
    "old = row",
    "old.append({n})",
    "row = old",
    "rows.append(old)",
    "book.append(rows)",
    "boxes.append(box)",
    "box.rows.append([{n}])",
    "box.rows.append(row)",
    "box.put(row)",
    "box.grow({n})",
    "rows.append(box.one)",
    "row = box.one",
    "rows = []",
    "box = Box()",
    "row.clear()",
]
WHOLE = [
    ["for one in rows:", "    one.append({n})"],
    ["if rows:", "    rows[-1].append({n})"],
    ["if rows:", "    row = rows.pop()"],
    ["if boxes:", "    boxes[-1].one.append({n})"],
    ["cells = [{n}, 1]", "rows.append(cells)"],
    ["cells = [{n}]", "cells.append(2)", "rows.append(cells)", "cells = [0]"],
]


class Writer:
    """Writes one function."""

    def __init__(self, random: Random):
        self.random = random
        self.loops = 0

    def indented(self, lines: list[str]) -> list[str]:
        """The same lines in a block."""
        return [f"    {line}" for line in lines]

    def few(self, number: str, deep: int, most: int) -> list[str]:
        """Some lines, in which there is a `number`."""
        count = self.random.randint(1, most)
        return [line for _ in range(count) for line in self.some(number, deep)]

    def some(self, number: str, deep: int) -> list[str]:
        """What one line does, or some that belong together."""
        what = self.random.random()
        if what < 0.3 and deep < 3:
            return self.choice(number, deep)
        if what < 0.36 and deep < 2:
            return self.loop(deep)

        if what < 0.62:
            lines = self.random.choice(PAIRS)
        elif what < 0.72:
            lines = self.random.choice(WHOLE)
        else:
            lines = [self.random.choice(LINES)]
        return [line.replace("{n}", number) for line in lines]

    def choice(self, number: str, deep: int) -> list[str]:
        """An `if` or a `match`, with what leaves the turn of a loop now and then."""
        asked = self.random.choice([f"{number} % 2 == 0", f"{number} == 1", "len(row) > 1"])
        body = self.few(number, deep + 1, 2)
        if self.loops and self.random.random() < 0.2:
            body.append(self.random.choice(["continue", "break"]))

        if self.random.random() < 0.2:
            other = self.few(number, deep + 1, 2)
            cases = ["    case 0:", *self.indented(self.indented(body))]
            cases += ["    case _:", *self.indented(self.indented(other))]
            return [f"match {number} % 3:", *cases]

        lines = [f"if {asked}:", *self.indented(body)]
        if self.random.random() < 0.4:
            lines += ["else:", *self.indented(self.few(number, deep + 1, 2))]
        return lines

    def loop(self, deep: int) -> list[str]:
        """A loop with some lines."""
        self.loops += 1
        number = f"n{self.loops}"
        body = self.few(number, deep + 1, 4)
        return [f"for {number} in range({self.random.randint(2, 5)}):", *self.indented(body)]


def function(name: str, random: Random) -> str:
    """A function without parameters, which gives a text of all that it made."""
    writer = Writer(random)
    lines = [
        "rows: list[list[int]] = []",
        "book: list[list[list[int]]] = []",
        "boxes: list[Box] = []",
        "row: list[int] = []",
        "old: list[int] = [7]",
        "box = Box()",
        *writer.loop(0),
        *(writer.few("9", 1, 2) if random.random() < 0.6 else []),
        "all = [(one.one, one.rows) for one in boxes]",
        'return f"{rows} {book} {row} {old} {box.one} {box.rows} {all}"',
    ]
    return "\n".join([f"def {name}() -> str:", *writer.indented(lines)]) + "\n"
