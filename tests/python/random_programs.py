"""Random functions that put lists into lists, objects, tuples and enums, give them more names, and
change them, also where something fails on the way."""

from random import Random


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
            "slot": ["s"],
            "pair": ["p"],
            "holder": ["h"],
            "base": ["b"],
            "stack": ["t"],
            "guard": ["g"],
            "spot": ["o"],
            "places": ["w"],
            "inner": [],
        }
        self.count = 0
        self.loops = 0
        self.tries = 0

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
        ways += [f"{inner}(2)" for inner in self.names["inner"]]
        ways += [
            f"len({self.one('guard')})",
            f"{self.one('guard')}[0]",
            f"{self.one('base')}.size()",
            f"{self.one('spot')}.x",
            f"{self.one('places')}.get({self.one('spot')}, 0)",
        ]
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
            f"picked({self.one('slot')})",
            f"{self.one('pair')}[0]",
            f"{self.one('pair')}[1][0]",
            f"halves({row})[1] or [2]",
            "[3, 1]",
        ]
        holder, stack, guard = (self.one(kind) for kind in ("holder", "stack", "guard"))
        ways += [
            f"{holder}.look()",
            f"{self.one('base')}.row",
            f"{stack}.items[0]",
            f"{stack}.top({row})",
            f"{guard}.row",
            f"[n + 1 for n in {guard}]",
            f"chosen({rows}, {row})",
            f"wrapped({row}).items[0]",
            f"mapped({row}, lambda n: n + len({self.one('row')}))",
            f"looked(Plain({row}))",
        ]
        if self.tries:
            ways += [f"[risky({row})]", f"picky({row}, {self.random.randint(1, 9)})"] * 3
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
                f"{self.one('pair')}[1]",
                f"[one for one, _ in [({row}, 1), ({self.row(1)}, 2)]]",
                f"{self.one('stack')}.items",
                f"mapped({rows}, lambda one: one + [2])",
                f"mapped({rows}, lambda one: clone(one))",
                f"passing({rows}, lambda one: len(one) > len({row}))",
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
                f"poke({self.one('slot')}, {n})",
                f"{self.one('pair')}[0].append({n})",
                f"{self.one('pair')}[1].append({self.row()})",
                f"{rows}[0], {rows}[-1] = {rows}[-1], {rows}[0]",
                f"{row}[0], {row}[-1] = {row}[-1], {row}[0]",
                f"{row}, {self.one('row')} = {self.row()}, {self.row()}",
                f"{row}, {rows} = {self.one('pair')}",
                f"{row}, {rows} = paired({self.row()}, {self.rows()})",
                *self.change_of_objects(),
            ]
        )

    def change_of_objects(self) -> list[str]:
        """Lines that change something by a method, a trait, or a function that is a value."""
        holder, base, stack = (self.one(kind) for kind in ("holder", "base", "stack"))
        guard, rows, row, n = self.one("guard"), self.one("rows"), self.one("row"), self.number()
        return [
            f"{holder}.feed({self.row()})",
            f"{holder}.twice({self.row()})",
            f"fed({holder}, {self.row()})",
            f"{base}.grow({n})",
            f"{row}.append(grown({base}, {n}))",
            f"{stack}.push({self.row()})",
            f"{stack}.items[0].append({n})",
            f"{guard}[0] = {n}",
            f"{guard}.row = {self.row()}",
            f"each({rows}, lambda one: len(one))",
            f"each({rows}, lambda one: len({row}))",
            *self.change_of_keys(),
        ]

    def change_of_keys(self) -> list[str]:
        """Lines that change a key, or a dict that has some."""
        spot, places, n = self.one("spot"), self.one("places"), self.number()
        return [
            f"{spot}.x = {n}",
            f"{spot}.y += {n}",
            f"{spot}.y = moved({spot}, {n})",
            f"{places}[{self.spot()}] = {n}",
            f"noted({places}, {self.spot()}, {n})",
            f"{places}.pop({spot}, 0)",
        ]

    def spot(self) -> str:
        """An object that can be a key."""
        spot, places, n = self.one("spot"), self.one("places"), self.random.randint(0, 3)
        ways = [spot, spot, f"Spot({n}, 1)", f"clone({spot})", f"spot_of({places}, {spot})"]
        return self.random.choice([*ways, f"list({places})[0]"])

    def places(self) -> str:
        """A dict whose keys are objects."""
        spot, places = self.one("spot"), self.one("places")
        ways = [places, f"{{{self.spot()}: 1, {self.spot()}: 2}}", f"clone({places})"]
        return self.random.choice([*ways, f"{{one: one.x for one in [{spot}, {self.spot()}]}}"])

    def slot(self) -> str:
        """An enum with lists in it."""
        n = self.random.randint(0, 9)
        ways = [self.one("slot"), f"Slot.Full({self.row()}, {n})", f"Slot.Many({self.rows()})"]
        return self.random.choice([*ways, "Slot.Free", f"clone({self.one('slot')})"])

    def pair(self) -> str:
        """A tuple with lists in it."""
        ways = [self.one("pair"), f"({self.row()}, {self.rows()})"]
        return self.random.choice([*ways, f"paired({self.row()}, {self.rows()})"])

    def assign(self) -> str:
        """A name that gets a value."""
        kinds = ["row", "row", "row", "rows", "rows", "box", "d", "maybe", "slot", "pair"]
        kinds += ["holder", "base", "stack", "guard", "spot", "places"]
        kind = self.random.choice(kinds)
        value = {
            "row": self.row,
            "rows": self.rows,
            "maybe": self.maybe,
            "slot": self.slot,
            "pair": self.pair,
            "spot": self.spot,
            "places": self.places,
            "box": lambda: self.random.choice(
                [
                    self.one("box"),
                    f"Box({self.rows()}, {self.row()})",
                    f"boxed({self.rows()}, {self.row()})",
                    f"clone({self.one('box')})",
                ]
            ),
            "d": lambda: self.random.choice([self.one("d"), f"{{'k': {self.row()}}}"]),
            **{name: lambda name=name: self.object(name) for name in ("holder", "base")},
            **{name: lambda name=name: self.object(name) for name in ("stack", "guard")},
        }[kind]()

        name, said = self.new(kind), ""
        if name not in self.names[kind]:
            self.names[kind].append(name)
            said = {"holder": ": any Holder", "base": ": any Base"}.get(kind, "")
        return f"{name}{said} = {value}"

    def object(self, kind: str) -> str:
        """An object with a method that the language calls, a trait, or a class above."""
        guard = self.one("guard")
        news = {
            "holder": [f"Plain({self.row()})", f"Deep({self.rows()})"],
            "base": [f"Base({self.row()})", f"Sub({self.row()}, {self.row()})"],
            "stack": [f"Stack({self.rows()})", f"wrapped({self.row()})"],
            "guard": [f"Guard({self.row()})", f"Guard({self.row()}, 2)", f"{guard} + {guard}"],
            "least": [
                f"least([{guard}, {self.one('guard')}], {self.one('guard')})",
                f"sorted([{guard}, {self.one('guard')}])[0]",
            ],
        }
        news = news[kind] + (news["least"] if kind == "guard" else [])
        one = self.one(kind)
        return self.random.choice([one, f"clone({one})", *news, *news])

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
            elif way < 0.87:
                out += self.loop(deep)
            elif way < 0.92:
                out += self.cases(deep)
            elif way < 0.95:
                out += self.trying(deep)
            elif way < 0.965:
                out += self.holding(deep)
            elif way < 0.98:
                out += self.function_inside(deep)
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
        if way < 0.08:
            before = list(self.names["spot"])
            self.names["spot"].append(name)
            lines = [f"{space}for {name} in {self.one('places')}:", *self.inner(deep)]
            self.names["spot"] = before
        elif way < 0.35:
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

    def cases(self, deep: int) -> list[str]:
        """A `match` that looks into something."""
        space = "    " * deep
        self.count += 1
        one, two = f"row{self.count}", f"other{self.count}"

        if self.random.random() < 0.5:
            before = {kind: list(names) for kind, names in self.names.items()}
            lines = [f"{space}match {self.one('slot')}:", f"{space}    case Slot.Full({one}, _):"]
            lines += self.inner(deep + 1, one)
            lines.append(f"{space}    case Slot.Many({two}):")
            self.names["rows"].append(two)
            lines += self.inner(deep + 1)
            self.names = before
            return [*lines, f"{space}    case _:", *self.inner(deep + 1)]

        lines = [f"{space}match {self.one('rows')}:", f"{space}    case [{one}, {two}]:"]
        lines += self.inner(deep + 1, one, two)
        if self.random.random() < 0.5:
            lines += [f"{space}    case [{one}, *_]:", *self.inner(deep + 1, one)]
        else:
            asked = self.random.choice([one, *self.names["rows"]])
            lines += [f"{space}    case [*_, {one}] if len({asked}) > 1:"]
            lines += self.inner(deep + 1, one)
        return [*lines, f"{space}    case _:", *self.inner(deep + 1)]

    def holding(self, deep: int) -> list[str]:
        """A `with`, whose value does something in the end."""
        space = "    " * deep
        if self.random.random() < 0.4:
            return [f"{space}with {self.one('guard')}:", *self.inner(deep)]

        self.count += 1
        name, given = f"guard{self.count}", self.object("guard")
        before = list(self.names["guard"])
        self.names["guard"].append(name)
        lines = [f"{space}with ({given}) as {name}:", *self.inner(deep)]
        self.names["guard"] = before
        return lines

    def function_inside(self, deep: int) -> list[str]:
        """A function in this one, which looks at what has a name around it."""
        space = "    " * deep
        self.count += 1
        name, row = f"inner{self.count}", self.one("row")
        self.names["inner"].append(name)

        lines = [f"{space}def {name}(n: int) -> int:"]
        if self.random.random() < 0.5:
            lines += [f"{space}    if len({row}) > n:", f"{space}        return {row}[0]"]
        return [*lines, f"{space}    return n + len({self.one('row')})"]

    def trying(self, deep: int) -> list[str]:
        """Lines that may fail, and what happens then."""
        space = "    " * deep
        self.tries += 1
        lines = [f"{space}try:", *self.inner(deep)]
        self.tries -= 1
        lines.append(f"{space}    {self.one('row')}.append(risky({self.one('row')}))")

        way = self.random.random()
        lines += [f"{space}except Bad:", *self.inner(deep)]
        if way < 0.4:
            lines += [f"{space}else:", *self.inner(deep)]
        if way > 0.2:
            # Nothing leaves a loop from there.
            loops, self.loops = self.loops, 0
            lines += [f"{space}finally:", *self.inner(deep)]
            self.loops = loops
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
    shown += [f"slot_shown({slot})" for slot in writer.names["slot"]]
    shown += [f"shown({one}[0]) + '.' + all_shown({one}[1])" for one in writer.names["pair"]]

    shown += [f"shown({holder}.look())" for holder in writer.names["holder"]]
    shown += [f"shown({base}.row) + str({base}.size())" for base in writer.names["base"]]
    shown += [f"all_shown({stack}.items)" for stack in writer.names["stack"]]
    shown += [f"shown({guard}.row) + str({guard}.seen)" for guard in writer.names["guard"]]

    shown += [f"str({spot}.x) + '.' + str({spot}.y)" for spot in writer.names["spot"]]
    shown += [f"places_shown({places})" for places in writer.names["places"]]

    # Not everything is looked at, so that some of it may be changed without anybody noticing.
    looked = [one for one in shown if random.random() < 0.6] or shown[:1]
    lines = [
        f"def {name}() -> str:",
        "    a = [2, 1]",
        "    r = [[5], [6, 4]]",
        "    x = Box([[8]], [9])",
        "    d = {'k': [0, 1]}",
        "    m: list[int] | None = [3]",
        "    s = Slot.Full([4, 4], 1)",
        "    p = ([1], [[2], [3]])",
        "    h: any Holder = Plain([7, 7])",
        "    b: any Base = Sub([1], [2, 3])",
        "    t = Stack([[4], [5, 5]])",
        "    g = Guard([3, 2])",
        "    o = Spot(1, 1)",
        "    w = {Spot(0, 0): 5}",
        *body,
        "    return " + " + ';' + ".join(looked),
    ]
    return "\n".join(lines) + "\n"
