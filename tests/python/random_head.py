"""The classes and functions that random functions use."""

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


enum Slot:
    Full(row: list[int], n: int)
    Many(rows: list[list[int]])
    Free


class Bad(Exception):
    pass


def risky(row: list[int]) -> int raises Bad:
    if len(row) > 2:
        raise Bad("long")
    return row[0]


def picky(mutable row: list[int], n: int) -> list[int] raises Bad:
    row.append(n)
    if n > 5:
        raise Bad("large")
    return row


def picked(slot: Slot) -> list[int]:
    match slot:
        case Slot.Full(row, _):
            return row
        case Slot.Many(rows) if len(rows) > 0:
            return rows[0]
        case _:
            return [6]


def poke(mutable slot: Slot, n: int):
    match slot:
        case Slot.Full(row=row):
            row.append(n)
        case Slot.Many(rows):
            for row in rows:
                row.append(n)
        case Slot.Free:
            pass


def paired(row: list[int], rows: list[list[int]]) -> tuple[list[int], list[list[int]]]:
    return row, rows


def halves(row: list[int]) -> tuple[list[int], list[int]]:
    return row[:1], row[1:]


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


def slot_shown(slot: Slot) -> str:
    match slot:
        case Slot.Full(row, n):
            return f"{shown(row)}*{n}"
        case Slot.Many(rows):
            return all_shown(rows)
        case Slot.Free:
            return "free"


class Stack[T]:
    items: list[T]

    def push(mutable self, item: T):
        self.items.append(item)

    def top(self, other: T) -> T:
        return self.items[-1] if self.items else other


class Guard:
    row: list[int]
    seen: int

    def __init__(self, row: list[int], more: int = 0):
        self.row = row
        self.seen = len(row) + more

    def __enter__(mutable self) -> Guard:
        return self

    def __exit__(mutable self):
        self.row.append(self.seen)

    def __len__(self) -> int:
        return len(self.row)

    def __getitem__(self, at: int) -> int:
        return self.row[at]

    def __setitem__(mutable self, at: int, n: int):
        self.row[at] = n

    def __add__(self, other: Guard) -> Guard:
        return Guard(self.row + other.row)

    def __iter__(self) -> list[int]:
        return self.row

    def __lt__(self, other: Guard) -> bool:
        return self.seen < other.seen


class Spot:
    x: int
    y: int

    def __hash__(self) -> int:
        return hash((self.x, self.y))


def moved(mutable spot: Spot, n: int) -> int:
    spot.y = n
    return spot.x


def noted(mutable places: dict[Spot, int], spot: Spot, n: int):
    places[spot] = n


def spot_of(places: dict[Spot, int], other: Spot) -> Spot:
    spots = list(places)
    return spots[0] if spots else other


def places_shown(places: dict[Spot, int]) -> str:
    known = len([1 for spot in list(places) if spot in places])
    return "/".join([f"{spot.x}.{spot.y}={n}" for spot, n in places.items()]) + str(known)


trait Holder:
    def look(self) -> list[int]

    def feed(mutable self, row: list[int])

    def twice(mutable self, row: list[int]):
        self.feed(row)
        self.feed(clone(row))


class Plain(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row = row


class Deep(Holder):
    inside: list[list[int]]

    def look(self) -> list[int]:
        return self.inside[0][:] if self.inside else [1]

    def feed(mutable self, row: list[int]):
        self.inside.append(row)


class Base:
    row: list[int]

    def grow(mutable self, n: int):
        self.row.append(n + self.size())

    def size(self) -> int:
        return len(self.row)


class Sub(Base):
    extra: list[int]

    def grow(mutable self, n: int):
        super().grow(n)
        self.extra.append(n)

    def size(self) -> int:
        return super().size() + len(self.extra)


def chosen[T](items: list[T], other: T) -> T:
    return items[0] if len(items) > 1 else other


def least[T: Ordered](items: list[T], other: T) -> T:
    best = other
    for item in items:
        if item < best:
            best = item
    return best


def wrapped[T](item: T) -> Stack[T]:
    return Stack([item])


def mapped[T, U](items: list[T], change: (T) -> U) -> list[U]:
    return [change(item) for item in items]


def passing(rows: list[list[int]], test: (list[int]) -> bool) -> list[list[int]]:
    return [row for row in rows if test(row)]


def each(mutable rows: list[list[int]], by: (list[int]) -> int):
    for row in rows:
        row.append(by(row))


def looked[T: Holder](holder: T) -> list[int]:
    return holder.look()


def fed(mutable holder: any Holder, row: list[int]):
    holder.feed(row)


def grown(mutable base: any Base, n: int) -> int:
    base.grow(n)
    return base.size()
"""
