"""Random functions that put lists into lists, give them more names, and change them."""

from random import Random

HEAD = """
class Box:
    rows: list[list[int]] = []
    one: list[int] = []
    other: list[int] | None = None

    def put(mutable self, row: list[int]):
        self.rows.append(row)

    def grow(mutable self, n: int):
        for row in self.rows:
            row.append(n)
        self.one.append(n)

    def first(self) -> list[int]:
        return self.rows[0] if self.rows else [0]


def same(row: list[int]) -> list[int]:
    return row


def fresh(row: list[int]) -> list[int]:
    return [n + 1 for n in row]


def longer(row: list[int], rows: list[list[int]]) -> list[int]:
    return row if len(row) > len(rows) else rows[0]


def add(mutable row: list[int], n: int) -> int:
    row.append(n)
    return len(row)


def spread(mutable rows: list[list[int]], n: int):
    for row in rows:
        row.append(n)


def keep(mutable rows: list[list[int]], row: list[int]):
    rows.append(row)


def last(mutable rows: list[list[int]]) -> list[int]:
    return rows[-1]


def move(mutable box: Box):
    box.one = box.rows.pop()


def turn(mutable rows: list[list[int]]):
    rows.insert(0, rows.pop())


def begin(mutable rows: list[list[int]]) -> int:
    row = [8]
    rows.append(row)
    return len(row)


def both(first: list[list[int]], second: list[list[int]]) -> list[list[int]]:
    return first + second


def boxed(rows: list[list[int]], row: list[int]) -> Box:
    return Box(rows, row)


def through(mutable rows: list[list[int]], row: list[int]):
    keep(rows, row)


def join(mutable first: list[list[int]], second: list[list[int]]):
    first.extend(second)


def trade(mutable first: list[list[int]], mutable second: list[list[int]]):
    second.append(first.pop())


def fill(mutable box: Box, rows: list[list[int]], row: list[int]):
    box.one = row
    box.rows += rows


def found(rows: list[list[int]], n: int) -> list[int] | None:
    return rows[n] if len(rows) > n else None


def given(row: list[int] | None) -> list[int] | None:
    return row


def leave(mutable box: Box, row: list[int] | None):
    box.other = row


def shown(row: list[int]) -> str:
    return ",".join([str(n) for n in row])


def all_shown(rows: list[list[int]]) -> str:
    return "/".join([shown(row) for row in rows])


def maybe_shown(row: list[int] | None) -> str:
    return "-" if row is None else shown(row)
"""


class Writer:
    """Writes one function. It knows which names there are, and of what kind."""

    def __init__(self, random: Random):
        self.random = random
        self.names: dict[str, list[str]] = {
            "row": ["a"],
            "rows": ["r"],
            "box": ["x"],
            "d": ["d"],
            "maybe": ["m"],
        }
        self.count = 0
        self.loops = 0

    def one(self, kind: str) -> str:
        """A name of a kind."""
        return self.random.choice(self.names[kind])

    def new(self, kind: str) -> str:
        """A new name of a kind, or now and then one that is there."""
        if self.random.random() < 0.25:
            return self.one(kind)
        self.count += 1
        return f"{kind}{self.count}"

    def number(self) -> str:
        """An int."""
        ways = ["1", "7", f"len({self.one('row')})", f"{self.one('row')}[0]", "add_to"]
        way = self.random.choice(ways)
        return f"add({self.one('row')}, 3)" if way == "add_to" else way

    def row(self, deep: int = 0) -> str:
        """A list of ints: a name, a part of something, or something new."""
        row, rows, box, d = (self.one(kind) for kind in ("row", "rows", "box", "d"))
        ways = [
            row,
            row,
            f"{rows}[0]",
            f"{rows}[-1]",
            f"{box}.one",
            f"{d}['k']",
            f"{box}.rows[0]",
            f"{box}.first()",
            f"same({row})",
            f"fresh({row})",
            f"longer({row}, {rows})",
            f"last({rows})",
            f"{row}[:]",
            f"sorted({row})",
            f"{row} + [4]",
            f"[n * 2 for n in {row}]",
            f"clone({row})",
            f"{d}.get('q', {row})",
            f"{rows}.pop()",
            f"{box}.rows.pop(0)",
            f"{d}.pop('q')",
            f"{self.one('maybe')} or [5]",
            f"{self.one('maybe')} or {row}",
            "[3, 1]",
        ]
        if deep < 1:
            ways.append(f"{self.row(1)} if len({row}) > 2 else {self.row(1)}")
        return self.random.choice(ways)

    def rows(self) -> str:
        """A list of lists."""
        row, rows, box, d = (self.one(kind) for kind in ("row", "rows", "box", "d"))
        return self.random.choice(
            [
                rows,
                f"{box}.rows",
                f"{rows}[:]",
                f"[one for one in {rows}]",
                f"[one[:] for one in {rows}]",
                f"[{self.row()}, {self.row()}]",
                f"[{self.row()}]",
                f"{rows} + [{self.row()}]",
                f"clone({rows})",
                f"sorted({rows}, key=lambda one: len(one))",
                f"list({d}.values())",
                f"both({rows}, {self.one('rows')})",
                f"[{row} for _ in range(2)]",
                f"[{row}[:] for _ in range(2)]",
            ]
        )

    def maybe(self) -> str:
        """A list of ints, or None."""
        rows, box, maybe = (self.one(kind) for kind in ("rows", "box", "maybe"))
        return self.random.choice(
            [
                maybe,
                f"{box}.other",
                f"found({rows}, {self.random.randint(0, 2)})",
                f"given({maybe})",
                f"given({self.row()})",
                f"{self.one('d')}.get('q')",
                f"{self.row()} if len({rows}) > 1 else None",
                f"clone({maybe})",
            ]
        )

    def change(self) -> str:
        """A line that changes something."""
        row, rows, box, d = (self.one(kind) for kind in ("row", "rows", "box", "d"))
        n = self.number()
        return self.random.choice(
            [
                f"{row}.append({n})",
                f"{row}.append({n})",
                f"{row}[0] = {n}",
                f"{row}[0] += {n}",
                f"{row} += {self.row()}",
                f"{row}.sort()",
                f"{row}.extend({self.row()})",
                f"{rows}[0].append({n})",
                f"{rows}[-1][0] = {n}",
                f"{rows}[0] = {self.row()}",
                f"{rows}.append({self.row()})",
                f"{rows}.insert(0, {self.row()})",
                f"{rows}.reverse()",
                f"{box}.one = {self.row()}",
                f"{box}.one.append({n})",
                f"{box}.rows = {self.rows()}",
                f"{box}.put({self.row()})",
                f"{box}.grow({n})",
                f"{d}['k'] = {self.row()}",
                f"{d}['q'] = {self.row()}",
                f"{d}['k'].append({n})",
                f"add({row}, {n})",
                f"add({rows}[0], {n})",
                f"spread({rows}, {n})",
                f"keep({rows}, {self.row()})",
                f"move({box})",
                f"through({rows}, {self.row()})",
                f"through({box}.rows, {box}.one)",
                f"join({rows}, {self.rows()})",
                f"trade({rows}, {box}.rows)",
                f"trade({rows}, {self.one('rows')})",
                f"fill({box}, {self.rows()}, {self.row()})",
                f"turn({rows})",
                f"begin({rows})",
                f"{box}.other = {self.maybe()}",
                f"leave({box}, {self.maybe()})",
                f"{rows}.pop()",
            ]
        )

    def assign(self) -> str:
        """A name that gets a value."""
        kind = self.random.choice(["row", "row", "row", "rows", "rows", "box", "d", "maybe"])
        value = {
            "row": self.row,
            "rows": self.rows,
            "maybe": self.maybe,
            "box": lambda: self.random.choice(
                [
                    self.one("box"),
                    f"Box({self.rows()}, {self.row()})",
                    f"boxed({self.rows()}, {self.row()})",
                    f"clone({self.one('box')})",
                ]
            ),
            "d": lambda: self.random.choice([self.one("d"), f"{{'k': {self.row()}}}"]),
        }[kind]()

        name = self.new(kind)
        if name not in self.names[kind]:
            self.names[kind].append(name)
        return f"{name} = {value}"

    def lines(self, deep: int, count: int) -> list[str]:
        """The lines of a block, and of those below it."""
        out: list[str] = []
        space = "    " * deep

        for _ in range(count):
            way = self.random.random()
            if self.loops and way < 0.05:
                out.append(f"{space}if len({self.one('row')}) > {self.random.randint(1, 4)}:")
                out.append(f"{space}    {self.random.choice(['break', 'continue'])}")
            elif way < 0.42:
                out.append(space + self.assign())
            elif way < 0.8 or deep > 2:
                out.append(space + self.change())
            elif way < 0.9:
                out += self.loop(deep)
            else:
                out += self.branches(deep)
        return out

    def inner(self, deep: int, *names: str) -> list[str]:
        """The lines of a deeper block, where `names` are more lists. New names end with it."""
        before = {kind: list(names) for kind, names in self.names.items()}
        self.names["row"] += names

        lines = self.lines(deep + 1, self.random.randint(1, 3))
        self.names = before
        return lines

    def loop(self, deep: int) -> list[str]:
        """A `for`, through numbers or through lists."""
        space = "    " * deep
        self.count += 1
        name, other = f"row{self.count}", f"other{self.count}"
        first, second = (self.source() for _ in range(2))

        way = self.random.random()
        self.loops += 1
        if way < 0.35:
            head = f"for _ in range({self.random.randint(1, 2)}):"
            lines = [space + head, *self.inner(deep)]
        elif way < 0.75:
            lines = [f"{space}for {name} in {first}:", *self.inner(deep, name)]
        elif way < 0.85:
            lines = [f"{space}for at, {name} in enumerate({first}):", *self.inner(deep, name)]
        else:
            head = f"{space}for {name}, {other} in zip({first}, {second}):"
            lines = [head, *self.inner(deep, name, other)]
        self.loops -= 1
        return lines

    def source(self) -> str:
        """Lists to go through."""
        rows = self.one("rows")
        d, box = self.one("d"), self.one("box")
        ways = [rows, rows, f"{rows}[:]", f"list({rows})", f"{d}.values()", f"{box}.rows"]
        return self.random.choice(ways)

    def branches(self, deep: int) -> list[str]:
        """An `if`, often with an `else`."""
        space = "    " * deep
        head = f"{space}if len({self.one('row')}) > {self.random.randint(0, 4)}:"
        lines = [head, *self.inner(deep)]

        # A name that is asked for None is a list in the block below.
        if self.random.random() < 0.5:
            maybe = self.one("maybe")
            asks = self.random.choice([f"{maybe} is not None", maybe, f"not {maybe} is None"])
            lines = [f"{space}if {asks}:", *self.inner(deep, maybe)]
        if self.random.random() < 0.6:
            lines += [f"{space}else:", *self.inner(deep)]
        return lines


def function(name: str, random: Random) -> str:
    """A function that shows at its end everything that still has a name."""
    writer = Writer(random)
    body = writer.lines(1, random.randint(3, 8))
    shown = [f"shown({row})" for row in writer.names["row"]]
    shown += [f"all_shown({rows})" for rows in writer.names["rows"]]
    shown += [f"all_shown({box}.rows) + '.' + shown({box}.one)" for box in writer.names["box"]]
    shown += [f"maybe_shown({box}.other)" for box in writer.names["box"]]
    shown += [f"shown({d}['k'])" for d in writer.names["d"]]
    shown += [f"maybe_shown({maybe})" for maybe in writer.names["maybe"]]

    # Not everything is looked at, so that some of it may be changed without anybody noticing.
    looked = [one for one in shown if random.random() < 0.6] or shown[:1]
    lines = [
        f"def {name}() -> str:",
        "    a = [2, 1]",
        "    r = [[5], [6, 4]]",
        "    x = Box([[8]], [9])",
        "    d = {'k': [0, 1]}",
        "    m: list[int] | None = [3]",
        *body,
        "    return " + " + ';' + ".join(looked),
    ]
    return "\n".join(lines) + "\n"
