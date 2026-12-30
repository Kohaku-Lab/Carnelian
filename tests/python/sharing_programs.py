"""Small programs in which something is seen from two sides, or only looks like it."""

# Two sides would show different things in Rust, so the compiler has to refuse these.
REFUSED = {
    "the new row still holds what is put into it": """
def run() -> int:
    shared = [1]
    rows: list[list[list[int]]] = []
    rows.append([])
    rows[-1].append(shared)
    shared.append(2)
    return len(rows[-1][0])
""",
    "popping the new row exposes the shared row again": """
def run(base: list[list[int]]) -> int:
    rows = base[:]
    rows.append([])
    rows.pop()
    rows[-1].append(8)
    return len(base[-1])
""",
    "the first row is not the new last row": """
def run(base: list[list[int]]) -> int:
    rows = base[:]
    rows.append([])
    rows[0].append(8)
    return len(base[0])
""",
    "clearing one of two lists still leaves the other": """
def run(i: int) -> int:
    item = [1]
    rows = [[item], [item]]
    rows[i].clear()
    item.append(2)
    return len(rows[1 - i][0])
""",
    "clearing a list on only one path": """
def run(reset: bool) -> int:
    item = [1]
    rows = [item]
    if reset:
        rows.clear()
    item.append(2)
    return len(rows[0][0:2]) if rows else 0
""",
    "a new list goes to two places": """
def put(mutable rows: list[list[int]]) -> list[int]:
    a = [0]
    rows.append(a)
    return a

def run() -> int:
    r: list[list[int]] = []
    b = put(r)
    b.append(1)
    return len(r[0])
""",
    "a new list changes after it was lent out": """
def put(mutable rows: list[list[int]]):
    a = [0]
    rows.append(a)
    a.append(1)

def run() -> int:
    r: list[list[int]] = []
    put(r)
    return len(r[0])
""",
    "two arguments have something in common": """
def change(mutable u: list[list[int]], v: list[list[int]]) -> int:
    u[0].append(1)
    return len(v[0])

def run() -> int:
    a = [0]
    r = [a]
    s = [a]
    return change(r, s)
""",
    "one argument has something twice": """
def change(mutable u: list[list[int]]) -> int:
    u[0].append(1)
    return len(u[1])

def run() -> int:
    a = [0]
    r = [a, a]
    return change(r)
""",
    "an item that was there before": """
def run() -> int:
    a = [0]
    rows = [a, a]
    for i, row in enumerate(rows):
        if i == 1:
            row.append(1)
    return len(rows[0])
""",
    "an item that comes again": """
def run() -> int:
    n = 0
    a = [0]
    rows = [a, a]
    for row in rows:
        row.append(1)
        n += len(row)
    return n
""",
    "popping another index leaves the borrowed row": """
def run() -> int:
    rows = [[1], [2]]
    row = rows[0]
    rows.pop()
    row.append(3)
    return len(rows[0])
""",
    "pop leaves the same one there": """
def run() -> int:
    a = [0]
    r = [a, a]
    x = r.pop()
    x.append(1)
    return len(r[0])
""",
    "pop leaves something in common": """
def run() -> int:
    a = [0]
    r = [[a], [a]]
    x = r.pop()
    x[0].append(1)
    return len(r[0][0])
""",
    "two lists side by side": """
def run() -> int:
    r = [[0]]
    t = r[:]
    n = 0
    for x, y in zip(r, t):
        x.append(1)
        n += len(y)
    return n
""",
    "one of two objects gets another field": """
class Box:
    xs: list[int]

def run() -> int:
    a = [0]
    boxes = [Box(a), Box([2])]
    boxes[1].xs = [3]
    a.append(1)
    return len(boxes[0].xs)
""",
    "continue leads to the next turn": """
def run() -> int:
    a = [0]
    out: list[list[int]] = []
    for i in range(2):
        if i == 0:
            out.append(a)
            continue
        a.append(1)
        break
    return len(out[0])
""",
    "a comprehension holds one list twice": """
def run() -> int:
    a = [0]
    out = [a for _ in range(2)]
    out[0].append(1)
    return len(out[1])
""",
    "a default is given back": """
def same(xs: list[int] = []) -> list[int]:
    return xs

def run() -> int:
    a = same()
    a.append(1)
    return len(same())
""",
    "a tree goes into itself": """
class Tree:
    children: list[Tree] = []

def run() -> int:
    t = Tree()
    t.children.append(t)
    return len(t.children[0].children)
""",
    "a value is kept on a line that changes it": """
def grow(mutable xs: list[int]) -> int:
    xs.append(1)
    return 0

def count(rows: list[list[int]], n: int) -> int:
    return len(rows[0]) + n

def run() -> int:
    a = [0]
    return count([a], grow(a))
""",
    "a call moves something": """
class Two:
    left: list[list[int]] = []
    right: list[list[int]] = []

    def move(mutable self):
        self.right.append(self.left.pop())

def run() -> int:
    a = [0]
    two = Two([a])
    two.move()
    two.right[0].append(1)
    return len(a)
""",
    "a loop goes through what it changes elsewhere": """
def run() -> int:
    r = [[0], [1]]
    s = [r[1]]
    n = 0
    for row in r:
        s[0].append(1)
        n += len(row)
    return n
""",
    "a call puts it there through another call": """
def put(mutable r: list[list[int]], a: list[int]):
    r.append(a)

def bridge(mutable r: list[list[int]], a: list[int]):
    put(r, a)

def run() -> int:
    r: list[list[int]] = []
    a = [0]
    bridge(r, a)
    a.append(1)
    return len(r[0])
""",
    "a call puts one field into another": """
class Pair:
    rows: list[list[int]]
    a: list[int]

def put(mutable r: list[list[int]], a: list[int]):
    r.append(a)

def run() -> int:
    p = Pair([], [0])
    put(p.rows, p.a)
    p.a.append(1)
    return len(p.rows[0])
""",
    "a loop takes a name that is needed": """
def run() -> int:
    a = [1]
    for a in [[2]]:
        a.append(3)
    return len(a)
""",
    "a line takes away what it changes": """
def run() -> int:
    a = [[1], [2]]
    a[-1].append(a.pop()[0])
    return len(a[0])
""",
    "a line takes away an entry that it changes": """
def run() -> int:
    a = {0: [1], 1: [2]}
    a[1].append(a.pop(1)[0])
    return len(a)
""",
    "a line changes the number of an item": """
def run() -> int:
    a = [[1], [2]]
    at = [0, 1]
    a[at[0]].append(at.pop(0))
    return len(a[0])
""",
    "a list is added to a list that goes away": """
def run() -> int:
    a = [[1], [2]]
    a[-1] += a.pop()
    return a[0][0]
""",
    "a number is added in a list that goes away": """
def run() -> int:
    a = [[1], [2]]
    a[-1][0] += a.pop()[0]
    return a[0][0]
""",
    "a default changes the dict": """
def change(mutable d: dict[str, int]) -> int:
    d["a"] = 5
    return 0

def run() -> int:
    d = {"a": 1}
    return d.get("a", change(d))
""",
    "an argument is made of what the call changes": """
def change(mutable u: list[list[int]], v: list[list[int]]) -> int:
    u[0].append(1)
    return len(v[0])

def run() -> int:
    u = [[0]]
    return change(u, [u[0]])
""",
    "a method changes an item through another function": """
class Reader:
    rows: list[list[int]]

    def grow(mutable self):
        add(self.rows)

    def step(mutable self):
        self.grow()

def add(mutable rows: list[list[int]]):
    for row in rows:
        row.append(1)

def run() -> int:
    a = [0]
    reader = Reader([a])
    reader.step()
    return len(a)
""",
    "a tree changes one of its children": """
class Tree:
    size: int
    children: list[Tree] = []

    def grow(mutable self):
        for child in self.children:
            child.size += 1

def run() -> int:
    child = Tree(1)
    tree = Tree(2, [child])
    tree.grow()
    return child.size
""",
    "a list that a function may give back": """
def same(xs: list[int]) -> list[int] | None:
    return xs

def run() -> str:
    xs = [1]
    ys = same(xs)
    xs.append(2)
    return f"{ys}"
""",
    "an item that a function may find": """
def first(rows: list[list[int]]) -> list[int] | None:
    return rows[0] if rows else None

def run() -> int:
    rows = [[1]]
    row = first(rows)
    if row is not None:
        rows[0].append(2)
        return len(row)
    return 0
""",
    "an object that a function may give back": """
class User:
    n: int

def same(user: User) -> User | None:
    return user

def run() -> str:
    user = User(1)
    other = same(user)
    user.n += 2
    return f"{user} {other}"
""",
    "a trait gives a part of any that has it": """
trait Holder:
    def look(self) -> list[int]
    def feed(mutable self, row: list[int])

class Plain(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row = row

def looked(holder: any Holder) -> list[int]:
    return holder.look()

def run() -> int:
    a = [0]
    b = looked(Plain(a))
    a.append(1)
    return len(b)
""",
    "a trait gives a part of an open type": """
trait Holder:
    def look(self) -> list[int]
    def feed(mutable self, row: list[int])

class Plain(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row = row

def looked[T: Holder](holders: list[T]) -> list[int]:
    for holder in holders:
        return holder.look()
    return []

def run() -> int:
    a = [0]
    b = looked([Plain(a)])
    b.append(1)
    return len(a)
""",
    "a trait changes what it was given before": """
trait Holder:
    def look(self) -> list[int]
    def feed(mutable self, row: list[int])

class Plain(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row = row

class Adds(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row.append(9)
        self.row = row

def fed(mutable holder: any Holder, first: list[int], second: list[int]):
    holder.feed(first)
    holder.feed(second)

def run() -> int:
    a = [0]
    adds: any Holder = Adds([1])
    fed(adds, a, [2])
    return len(a)
""",
    "a trait keeps one thing twice": """
trait Holder:
    def look(self) -> list[int]
    def feed(mutable self, row: list[int])

class Plain(Holder):
    row: list[int]

    def look(self) -> list[int]:
        return self.row

    def feed(mutable self, row: list[int]):
        self.row = row

class Deep(Holder):
    rows: list[list[int]]

    def look(self) -> list[int]:
        return self.rows[0]

    def feed(mutable self, row: list[int]):
        self.rows.append(row)

def twice(mutable holder: any Holder, row: list[int]):
    holder.feed(row)
    holder.feed(row)

def run() -> int:
    deep: any Holder = Deep([])
    twice(deep, [0])
    return len(deep.look())
""",
    "a function looks at what gets another value": """
def run() -> int:
    n = 1

    def more(x: int) -> int:
        return x + n

    n = 5
    return more(1)
""",
    "a function looks at what changes": """
def applied(xs: list[int], change: (int) -> int) -> list[int]:
    return [change(x) for x in xs]

def grown(mutable xs: list[int], change: (int) -> int):
    xs.append(change(1))

def run() -> int:
    a = [1]
    grown(a, lambda x: x + len(a))
    return a[1]
""",
    "a function gives what it looks at": """
def rows(n: int, make: (int) -> list[int]) -> list[list[int]]:
    return [make(at) for at in range(n)]

def run() -> int:
    a = [0]
    all = rows(2, lambda at: a)
    all[0].append(1)
    return len(all[1])
""",
    "a type with an order gives one of several": """
class Team:
    points: int

    def __lt__(self, other: Team) -> bool:
        return self.points < other.points

def largest[T: Ordered](items: list[T]) -> T:
    best = items[0]
    for item in items:
        if best < item:
            best = item
    return best

def run() -> int:
    teams = [Team(1), Team(5)]
    best = largest(teams)
    best.points = 9
    return teams[1].points
""",
    "an open type keeps what it was given": """
class Stack[T]:
    items: list[T]

    def push(mutable self, item: T):
        self.items.append(item)

def run() -> int:
    a = [0]
    stack = Stack([[1]])
    stack.push(a)
    a.append(1)
    return len(stack.items[1])
""",
    "an object keeps what __init__ was given": """
class Keeps:
    row: list[int]

    def __init__(self, row: list[int]):
        self.row = row

def run() -> int:
    a = [0]
    keeps = Keeps(a)
    a.append(1)
    return len(keeps.row)
""",
}

# Ordinary programs, which do the same in both languages.
ACCEPTED = {
    "nested scans of the same rows": """
def run() -> int:
    rows = [[1], [2]]
    total = 0
    for a in rows:
        for b in rows:
            for c in rows:
                for d in rows:
                    for e in rows:
                        for f in rows:
                            for g in rows:
                                for h in rows:
                                    total += a[0] + b[0] + c[0] + d[0] + e[0] + f[0] + g[0] + h[0]
    return total
""",
    "a list that shares nothing any more": """
def run() -> int:
    a = [0]
    r = [a, [2]]
    scratch = [a, a]
    n = len(scratch)
    r[0].append(1)
    return n + len(r[0])
""",
    "one field grows while another is gone through": """
class Pair:
    src: list[list[int]]
    dst: list[list[int]]

    def fill(mutable self):
        for row in self.src:
            self.dst.append([len(row)])

def run() -> int:
    pair = Pair([[1], [2, 3]], [])
    pair.fill()
    pair.fill()
    pair.dst[1].append(7)
    return len(pair.dst) + len(pair.dst[1]) + len(pair.src)
""",
    "the row just read is popped": """
def run() -> int:
    rows = [[1], [2]]
    row = rows[-1]
    rows.pop()
    row.append(3)
    return sum(rows[0]) * 10 + sum(row)
""",
    "a list turns around": """
def run() -> int:
    r = [[0], [1, 2]]
    n = 0
    for i in range(5):
        x = r.pop()
        x.append(i)
        n = n * 3 + len(x)
        r.insert(0, x)
    return n + len(r[0])
""",
    "new objects in a loop": """
class Item:
    name: str
    tags: list[str] = []

def run() -> str:
    items: list[Item] = []
    for i in range(3):
        item = Item(str(i))
        item.tags.append("new")
        items.append(item)
    for item in items:
        item.tags.append(item.name)
    items[0].tags.append("first")
    return " ".join([",".join(item.tags) for item in items])
""",
    "groups in a dict": """
class Entry:
    kind: str
    total: int = 0

def run() -> str:
    entries = [Entry("a"), Entry("b"), Entry("a")]
    groups: dict[str, list[Entry]] = {}
    for entry in entries:
        entry.total += 1
        if entry.kind not in groups:
            groups[entry.kind] = []
        groups[entry.kind].append(entry)
    return " ".join([f"{kind}{len(group)}" for kind, group in groups.items()])
""",
    "rows of rows": """
def run() -> int:
    grid = [[0 for _ in range(3)] for _ in range(2)]
    for y in range(2):
        for x in range(3):
            grid[y][x] += x * y
    grid[0].append(9)
    return sum(grid[1]) + len(grid[0])
""",
    "a tree of new trees": """
class Tree:
    size: int
    children: list[Tree] = []

    def total(self) -> int:
        return self.size + sum([child.total() for child in self.children])

def run() -> int:
    tree = Tree(1)
    for i in range(3):
        child = Tree(i)
        child.children.append(Tree(i * 10))
        tree.children.append(child)
    tree.children[1].size = 5
    return tree.total()
""",
    "work that is taken from a list": """
def run() -> int:
    work = [[3], [1, 2]]
    n = 0
    while work:
        row = work.pop()
        if len(row) < 4:
            row.append(1)
            work.append(row)
        n += len(row)
    return n
""",
    "one line that changes a list twice": """
def run() -> int:
    a = [1, 2, 3]
    a.append(a.pop() + a.pop(0))
    for i in range(2):
        a.append(i)
    for i in range(3):
        a.append(i * a.pop(0))
        a[0] += a.pop()
    return sum(a)
""",
    "a key that looks at the list": """
def run() -> int:
    a = [3, 1, 2]
    b = sorted(a, key=lambda x: x + len(a))
    return b[0] * 10 + a[0]
""",
    "a reader gives what it has and moves on": """
class Word:
    text: str
    place: int

class Reader:
    words: list[Word]
    at: int = 0

    def next_word(mutable self) -> Word:
        self.at += 1
        return self.words[self.at - 1]

    def pair(mutable self) -> str:
        first = self.next_word()
        second = self.next_word()
        return first.text + second.text + str(self.at)

def run() -> str:
    reader = Reader([Word("a", 0), Word("b", 1)])
    return reader.pair() + str(reader.at)
""",
    "an object that holds what the caller gave moves on": """
class Reader:
    names: list[str]
    at: int = 0

    def step(mutable self) -> str:
        self.at += 1
        return self.names[self.at - 1]

def both(names: list[str]) -> str:
    reader = Reader(names)
    return reader.step() + reader.step()

def run() -> str:
    return both(["a", "b"])
""",
    "functions that take what they are given": """
class Song:
    title: str

class Album:
    songs: list[Song] = []

    def add(mutable self, take song: Song):
        self.songs.append(song)

def keep(take songs: list[Song]) -> list[Song]:
    return songs

def again(take songs: list[Song]) -> int:
    return len(keep(songs))

def name(take title: str) -> str:
    return title + "!"

def read(songs: list[Song]) -> int:
    return len(keep(songs)) + again(songs)

def run() -> str:
    songs = [Song("a")]
    album = Album()
    album.add(songs[0])
    album.add(Song(name("b")))
    total = len(keep([Song("c")])) + len(keep(songs)) + read(songs)
    return name(album.songs[1].title) + str(total) + name(str(total))
""",
    "only None as a value, and as a default": """
class User:
    n: int

def echo(xs: list[int] | None = None) -> list[int] | None:
    return xs

def name(user: User | None = None) -> str:
    return f"{user}"

def run() -> str:
    ages: dict[str, int | None] = {"a": None}
    users: dict[str, User | None] = {"a": None, "b": None}
    nobody: list[User | None] = [None]
    users["b"] = User(1)
    return f"{ages} {users} {nobody} {echo()} {echo([1])} {name()}"
""",
    "a list that may be None, changed by what is in it": """
def run() -> str:
    m: list[int] | None = [3]
    if m is not None:
        m.append(len(m))
        m.append(m[0])
        m.extend([n + 1 for n in m])
        m += m
        m.insert(len(m), m[1])
        m[0] = m[1] + len(m)
        m[1] += m[0]
        m.pop(m[1] - m[1])
    return f"{m}"
""",
    "a trait is given one thing after another": """
trait Holder:
    def look(self) -> list[int]
    def feed(mutable self, row: list[int])

class Counts(Holder):
    names: list[str]
    total: int = 0

    def look(self) -> list[int]:
        return [self.total]

    def feed(mutable self, row: list[int]):
        self.names.append(str(len(row)))
        self.total += sum(row)

def fed(mutable holder: any Holder, rows: list[list[int]], last: list[int]) -> int:
    for row in rows:
        holder.feed(row)
    holder.feed(last)
    return len(last)

def run() -> str:
    counts: any Holder = Counts([])
    rows = [[1, 2], [3]]
    n = fed(counts, rows, [4])
    rows[0].append(5)
    return f"{counts.look()} {n} {rows}"
""",
    "functions that look around": """
def applied(xs: list[int], change: (int) -> int) -> list[int]:
    return [change(x) for x in xs]

def run() -> str:
    a = [1, 2]
    more = len(a)

    def scaled(x: int) -> int:
        return x * more + a[0]

    b = applied(a, scaled)
    c = applied(b, lambda x: x + len(b))
    a.append(3)
    b.append(4)
    return f"{a} {b} {c}"
""",
    "a new board in every turn, filled by a function": """
class Board:
    cells: list[str]

def fill(mutable board: Board, cell: str):
    board.cells.append(cell)

def run() -> str:
    board = Board([])
    for turn in range(2):
        new = clone(board)
        for cell in ["a", "b"]:
            fill(new, cell + str(turn))
        board = new
    return f"{board}"
""",
}
