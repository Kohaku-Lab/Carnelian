"""Rust has nothing to say about what a program is compiled to, whatever its names are."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_causes import used
from test_family_files import write

SHOP = """export shade, thing, badThing, run_A, Gives, HTTPGet to python

type Id = int | str
type label = int | str
type eventNo = distinct int

MaxSize = 3
lower_limit = 4


enum shade:
    red
    Mixed(Part: int, other: str)


trait Speaker:
    def Speak(self, Loud: bool) -> str


class thing(Speaker):
    Name: str
    _Hidden: int = 1
    _hidden: int = 2
    _two__parts: int = 3

    def Speak(self, Loud: bool) -> str:
        return self.Name + str(Loud) + str(self._Hidden + self._hidden + self._two__parts)

    @property
    def Big(self) -> bool:
        return len(self.Name) > MaxSize

    @staticmethod
    def Build(N: int) -> thing:
        return thing("a" * N)


class Below(thing):
    More: int = 0


class badThing(Exception):
    Code: int


def run_A(First: int, second_B: Id = 2) -> Id raise badThing:
    Local = First + lower_limit
    if Local > 100:
        raise badThing(Local)
    return second_B


def run_a(First: int) -> int:
    return First


def Gives(One: thing, Color: shade) -> str:
    match Color:
        case shade.red:
            return One.Name
        case shade.Mixed(Part, other):
            return other + str(Part)


def holds[t](Item: t) -> t:
    return Item


def HTTPGet(Url: str, *Rest: int) -> int:
    return len(Url) + len(Rest)
"""
USER = """from .bigShop import Below, Gives, HTTPGet, eventNo, holds, run_A, run_a, shade, thing


def main():
    One = thing("tea")
    Two: thing = Below("x")
    print(One)
    print(One.Speak(True), One.Big, thing.Build(2).Name, Two.Speak(False))
    print(run_A(1) or stop, run_a(3), Gives(One, shade.Mixed(1, "m")), holds(3), eventNo(3))
    print(HTTPGet("ab", 1, 2))
"""
PRINTED = [
    "thing(Name='tea', _Hidden=1, _hidden=2, _two__parts=3)",
    "teaTrue6 False aa xFalse6",
    "2 3 m1 3 3",
    "4",
]
USE = """import carnelian

carnelian.allow_imports()
import bigShop as shop

one = shop.thing("tea")
print(one.Speak(True), one.Big, shop.thing.Build(2).Name, shop.run_A(1, second_B="q"))
print(shop.HTTPGet("a", 1), shop.Gives(one, shop.shade.Mixed(1, "m")), shop.badThing(Code=4).Code)
try:
    shop.run_A(First=200)
except shop.badThing as error:
    print(type(error).__name__, error.Code)
"""
TOGETHER = """async def twice(n: int) -> int:
    return n * 2


async def main():
    print([await twice(i) together for i in range(4)])


"""
BITS = """def main():
    a = 6
    b = 1
    print(a | (b + 2), a | (b << 1), a & (b | 2))
    print(a == 5 or (b == 1 and a == 6))
"""
CASES = """enum Wrap:
    Empty
    Item(n: int, s: str)


def test(n: Wrap) -> int:
    if n == Wrap.Item(1, "a"):
        return 1
    elif not (n != Wrap.Item(2, "b")) and len([Wrap.Item(1, "q")]) == 1:
        return 2
    while n == Wrap.Item(3, "c"):
        return 3
    match n == Wrap.Item(4, "d"):
        case True:
            return 4
        case _:
            pass
    return 5 if Wrap.Item(5, "e") == n else 6


def main():
    print([test(Wrap.Item(n, s)) for n, s in [(1, "a"), (2, "b"), (3, "c"), (4, "d"), (5, "e")]])
    print(test(Wrap.Empty))
"""
TYPES = """type Bad_Union = int | str
type Bad_Id = distinct int


enum Bad_Enum:
    Bad_Arm(Bad_Field: int)
    empty_arm


trait Bad_Trait:
    def Bad_Method(self, Bad_Arg: int) -> int


class Bad_Class(Bad_Trait):
    Bad_Val: int

    def Bad_Method(self, Bad_Arg: int) -> int:
        return self.Bad_Val + Bad_Arg


class Bad_Sub(Bad_Class):
    Extra_Val: int


class Box_T[T_A]:
    val_1: T_A


def either(Given: Bad_Union) -> Bad_Union:
    return Given


def main():
    c: Bad_Class = Bad_Sub(1, 2)
    print(c.Bad_Method(4), Bad_Id(5), Box_T(3).val_1, Bad_Enum.Bad_Arm(7), either("a"))
"""
MADE = """class Named:
    Name: str
    Size: int

    def __init__(self, Given__name: str):
        self.Name = Given__name
        self.Size = len(Given__name)


def main():
    print(Named("tea").Size)
"""
TEXT = """def told() -> str:
    rust:
        let s = r#"hello
struct foo {
pub fn Foo() {
world"#;
        return s.to_owned();


def main():
    print(told())
"""
AWAITED = """enum Wrap:
    Item(n: int, s: str)

    async def ok(self) -> bool:
        match self:
            case Wrap.Item(n, _):
                return n > 0


async def main():
    if await Wrap.Item(1, "a").ok():
        print("yes")
    match await Wrap.Item(2, "b").ok():
        case True:
            print("m")
        case False:
            print("no")
"""
TWO = """class Box[T]:
    _A: T
    _a: T
    _a_: T
    _two__parts: T

const__val = 7


def fn__two(x__y: int) -> int:
    loc__var = x__y + const__val
    return loc__var
"""
TWO_USED = """from .two__mod import Box, fn__two


def main():
    b = Box(1, 2, 3, 4)
    print(b, fn__two(5))
"""
# Python gets the name of the program, whatever else is named like what PyO3 needs.
ERRORS = [
    ("red", "ed"),
    ("r", "rr"),
    ("ref", "ef"),
    ("bad", "Crnbad"),
    ("bad", "CrnBad"),
    ("A", "CrnA"),
    ("bad_one", "BadOne"),
    ("Bad_Error", "bad__error"),
]
OPEN = """trait Bad_Speaker:
    def speak(self) -> str


class Dog(Bad_Speaker):
    name: str

    def speak(self) -> str:
        return self.name


class Counted[kind: Key, V_a]:
    rows: dict[kind, V_a]
    name: str = "t"

    def size(self) -> int:
        return len(self.rows)


class Plain[T_a]:
    item: T_a
    _kept: T_a


class Node[T_a]:
    item: T_a
    next: Node[T_a] | None = None


class Acting[T_a]:
    item: T_a
    act: (int) -> int


class Shown[T_a]:
    item: T_a

    def __repr__(self) -> str:
        return "shown"


class Said[T_a]:
    item: T_a

    def __str__(self) -> str:
        return "said"


class Equal[T_a]:
    item: T_a
    size: int

    def __eq__(self, other: Equal[T_a]) -> bool:
        return self.size == other.size


class Holder[T_a]:
    inner: own Shown[T_a]
    many: own list[own Plain[T_a]] = []

    def put(mutable self, item: T_a):
        self.many.append(Plain(item, item))


class Pair[kind, V_a]:
    key: kind
    value: V_a

    def swapped(self) -> Pair[V_a, kind]:
        return Pair(self.value, self.key)


def same[T_a](item: T_a) -> T_a:
    return item


def copied[T_a](items: list[T_a]) -> list[T_a]:
    return clone(items)


def main():
    plain = Plain(1, 2)
    print(plain, clone(plain), plain == clone(plain))
    node = Node(1, Node(2))
    print(node, clone(node) == node)
    print(clone(Acting(1, lambda x: x + 1)).act(2))
    print(Shown(1), clone(Shown("a")), Said(1), clone(Said(2)).item)
    print(clone(Equal(1, 1)) == Equal(2, 1))
    holder: Holder[int] = Holder(Shown(1))
    holder.put(3)
    print(holder, len(clone(holder).many))
    print(Pair(1, "a").swapped(), clone(Pair(1, [2])), same(4), copied([5]))
    table = Counted({"a": 1})
    print(table.size(), clone(table).size(), table == clone(table), table)
    speakers: list[any Bad_Speaker] = [Dog("d")]
    print(clone(speakers)[0].speak())
"""
ORDER = """class Sized[T]:
    item: T
    size: int

    def __lt__(self, other: Sized[T]) -> bool:
        return self.size < other.size


class Ranked[T]:
    item: T
    rank: int

    def __eq__(self, other: Ranked[T]) -> bool:
        return self.rank == other.rank

    def __lt__(self, other: Ranked[T]) -> bool:
        return self.rank < other.rank

    def __hash__(self) -> int:
        return self.rank

    def __le__(self, other: Ranked[T]) -> bool:
        return self.rank <= other.rank


def main():
    print(Sized("a", 1) < Sized("b", 2), Sized(1, 3) > Sized(2, 2))
    print(Ranked("a", 1) < Ranked("b", 2), Ranked([1], 3) <= Ranked([2], 2))
    print(Ranked(1, 1) == Ranked(2, 1))
"""
STORED = """class Box[T]:
    item: T


def main():
    box = Box(1)
    box.item = 99
    words = Box("a")
    words.item = "b"
    print(box.item, words.item)
"""
BELOW = """from std.regex import Regex


class Base:
    x: int


class Words(Base):
    found: Regex


def main():
    words = Words(2, Regex("a"))
    print(Base(1), words.x, words.found.is_match("a"))
"""


@pytest.fixture(params=["", "all"], ids=["tidy", "plain"], autouse=True)
def each_way(request: pytest.FixtureRequest, monkeypatch: pytest.MonkeyPatch):
    """Both ways to print a program, where a warning is an error."""
    monkeypatch.setenv("CARNELIAN_PLAIN", request.param)
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")


def printed(folder: Path, files: dict[str, str]) -> list[str]:
    """The lines that the last of these files prints."""
    write(folder, files)
    command = [sys.executable, "-m", "carnelian", "run", f"{list(files)[-1]}.crn"]
    ran = subprocess.run(
        command, cwd=folder, capture_output=True, encoding="utf-8", check=False, timeout=300
    )
    assert ran.returncode == 0, ran.stderr
    return ran.stdout.splitlines()


def test_names_may_have_capital_letters_anywhere(tmp_path: Path):
    """A type may begin with a small one, and a file and a function with a capital one."""
    assert printed(tmp_path, {"bigShop": SHOP, "user": USER}) == PRINTED


def test_python_finds_them_by_these_names(tmp_path: Path):
    """What Rust calls them in between is not seen."""
    write(tmp_path, {"bigShop": SHOP})
    assert used(tmp_path, USE) == ["teaTrue6 False aa q", "2 m1 4", "badThing 204"]


@pytest.mark.parametrize(
    ("source", "lines"),
    [
        (TOGETHER.rstrip() + "\n", ["[0, 2, 4, 6]"]),
        (BITS, ["7 6 2", "True"]),
        (CASES, ["[1, 2, 3, 4, 5]", "6"]),
        (TYPES, ["5 5 3 Bad_Enum.Bad_Arm(Bad_Field=7) a"]),
        (MADE, ["3"]),
        (TEXT, ["hello", "struct foo {", "pub fn Foo() {", "world"]),
        (AWAITED, ["yes", "m"]),
        (
            OPEN,
            [
                "Plain(item=1, _kept=2) Plain(item=1, _kept=2) True",
                "Node(item=1, next=Node(item=2, next=None)) True",
                "3",
                "shown shown said 2",
                "True",
                "Holder(inner=shown, many=[Plain(item=3, _kept=3)]) 1",
                "Pair(key='a', value=1) Pair(key=1, value=[2]) 4 [5]",
                "1 1 True Counted(rows={'a': 1}, name='t')",
                "d",
            ],
        ),
        (ORDER, ["True True", "True False", "True"]),
        (STORED, ["99 b"]),
        (BELOW, ["Base(x=1) 2 True"]),
    ],
    ids=[
        "together",
        "bits",
        "cases",
        "types",
        "made",
        "text",
        "awaited",
        "open",
        "order",
        "stored",
        "below",
    ],
)
def test_values_have_no_more_than_they_need(tmp_path: Path, source: str, lines: list[str]):
    """Brackets stay where the order needs them."""
    assert printed(tmp_path, {"main": source}) == lines


def test_two_lines_inside_of_a_name_are_taken_as_they_are(tmp_path: Path):
    """In a file, a function, its variables and the fields that only their class reads."""
    assert printed(tmp_path, {"two__mod": TWO, "main": TWO_USED}) == [
        "Box(_A=1, _a=2, _a_=3, _two__parts=4) 12"
    ]


@pytest.mark.parametrize(("one", "other"), ERRORS)
def test_errors_with_names_alike_stay_two(tmp_path: Path, one: str, other: str):
    """Each is raised and caught as itself."""
    source = f"""export {one}, {other}, fails to python


class {one}(Exception):
    pass


class {other}(Exception):
    pass


def fails(first: bool) raise {one}, {other}:
    if first:
        raise {one}("a")
    raise {other}("b")
"""
    use = f"""import carnelian

carnelian.allow_imports()
import alike

for first, kind in [(True, alike.{one}), (False, alike.{other})]:
    try:
        alike.fails(first)
    except kind as error:
        print(type(error).__name__, error)
"""
    write(tmp_path, {"alike": source})
    assert used(tmp_path, use) == [f"{one} a", f"{other} b"]


@pytest.mark.parametrize(
    "call_foo",
    [
        "class call_foo(Exception):\n    pass",
        "enum call_foo:\n    One",
        "class call_foo:\n    x: int = 1",
        "def call_foo() -> int:\n    return 2",
        "enum call:\n    foo\n    Bad_Arm(Size__q: int)",
    ],
    ids=["error", "enum", "class", "function", "variant"],
)
def test_a_function_has_a_name_that_nothing_else_has(tmp_path: Path, call_foo: str):
    """PyO3 makes a module of the name of each function."""
    name = "call" if call_foo.startswith("enum call:") else "call_foo"
    body = f"{call_foo}\n\n\ndef Foo() -> int:\n    return 1\n"
    write(tmp_path, {"alike": f"export {name}, Foo to python\n\n\n{body}"})
    use = "import carnelian\n\ncarnelian.allow_imports()\nimport alike\n\n"
    use += f"print(alike.Foo(), alike.{name}.__name__)\n"
    assert used(tmp_path, use) == [f"1 {name}"]


@pytest.mark.parametrize("below", ["", "    next: Row[t_a] | None = None\n"], ids=["flat", "round"])
def test_an_open_class_says_any_of_how_it_is_compared(tmp_path: Path, below: str):
    """Each of `==`, `<` and a hash alone, and all of them together."""
    methods = [
        "    def __eq__(self, other: Row[t_a]) -> bool:\n        return self.rank == other.rank\n",
        "    def __lt__(self, other: Row[t_a]) -> bool:\n        return self.rank < other.rank\n",
        "    def __hash__(self) -> int:\n        return self.rank\n",
    ]
    files = {}
    for which in range(8):
        said = [text for at, text in enumerate(methods) if which >> at & 1]
        source = f"class Row[t_a]:\n    item: t_a\n    rank: int\n{below}\n" + "\n".join(said)
        less = "Row(1, 1) < Row(1, 2)" if which & 2 else "True"
        source += f"\n\ndef told{which}() -> str:\n"
        source += f"    return str(Row(1, 2) == Row(3, 2)) + str({less})\n"
        files[f"row{which}"] = source.replace("Row", f"Row{which}")

    takes = "".join(f"from .row{which} import told{which}\n" for which in range(8))
    calls = ", ".join(f"told{which}()" for which in range(8))
    files["main"] = f"{takes}\n\ndef main():\n    print({calls})\n"
    own = ["TrueTrue" if which & 1 else "FalseTrue" for which in range(8)]
    assert printed(tmp_path, files) == [" ".join(own)]


def test_a_word_of_rust_is_a_name_like_any_other(tmp_path: Path):
    """What ends a function closes before a variable with such a name does."""
    path = Path(__file__).parents[1] / "corpus" / "both" / "words_of_rust.crn"
    lines = printed(tmp_path, {"main.crn": path.read_text(encoding="utf-8")})
    assert lines[:4] == ["210", "1 2 2", "7 3 2", "21 4 2"]
