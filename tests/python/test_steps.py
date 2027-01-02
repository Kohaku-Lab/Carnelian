"""Programs in `tests/corpus/steps`, made by their steps: Python and Rust print the same."""

import asyncio
import contextlib
import io
import subprocess
import sys
from pathlib import Path

import pytest
from as_python import as_python
from crates import to_rust
from test_run import run

STEPS = Path(__file__).resolve().parents[1] / "corpus" / "steps"
RUST_OUTPUT = {"parse_history": "42\n", "parse_message": "plain\n"}
PROGRAMS = [
    one
    for one in sorted(STEPS.glob("*.crn"))
    if one.stem not in RUST_OUTPUT and "def main():" in one.read_text(encoding="utf-8")
]


def run_program(program: Path, fixed_folder: Path) -> str:
    """The output of the compiled steps, or the error that prevents the program running."""
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )

    assert ran.returncode == 0, ran.stderr
    return ran.stdout


@pytest.mark.parametrize("name", RUST_OUTPUT)
def test_rust_checks_the_error_history(name: str, fixed_folder: Path):
    """Handwritten Rust checks the fields and concrete types of the errors."""
    program = STEPS / f"{name}.crn"
    assert "\n    rust:\n" in program.read_text(encoding="utf-8")
    assert run_program(program, fixed_folder) == RUST_OUTPUT[name]


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_it_prints_what_python_prints(program: Path, fixed_folder: Path):
    """The compiled program and its Python counterpart print the same lines."""
    output = run_program(program, fixed_folder)
    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        done = as_python(program.read_text(encoding="utf-8")).main()
        if done is not None:
            asyncio.run(done)
    assert len(output.splitlines()) > 1
    assert output.splitlines() == said.getvalue().splitlines()


@pytest.mark.parametrize("plain", ["", "cases", "all"])
def test_literal_match_evaluates_the_subject_and_guard_once(tmp_path: Path, plain, monkeypatch):
    """A guard is evaluated only when an alternative matches, and only for that arm."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    text = """def fetch(n: int) -> int:
    print("subject", n)
    return n


def positive(n: int) -> bool:
    print("guard", n)
    return n > 0


def pick(n: int) -> int:
    match fetch(n):
        case -1 | 1 if positive(n):
            return 12
        case -1:
            return 3
        case _:
            return 42


def main():
    for n in [-1, 1, 2]:
        print(pick(n))
"""
    expect = "subject -1\nguard -1\n3\nsubject 1\nguard 1\n12\nsubject 2\n42\n"
    assert run(tmp_path, text) == (0, expect, "")
    rust = to_rust(tmp_path / "main.crn")
    assert ("match fetch(n)" in rust) == (not plain)
    if not plain:
        assert "-1 | 1 if positive(n) => 12" in rust
        assert "_ => 42" in rust


def test_literal_match_on_borrowed_and_owned_strings(tmp_path: Path):
    """The scrutinee must stay a string slice when the item lookup gets inlined."""
    text = """def kind(line: str) -> str:
    parts = line.split(":")
    match parts[0]:
        case "a":
            return "first " + parts[1]
        case "b":
            return "second " + parts[1]
        case _:
            return parts[0]


def main():
    for line in ["a:one", "b:two", "c:three"]:
        label = kind(line)
        match label:
            case "first one" | "second two":
                print("seen")
            case _:
                print("other")
        print(label)
"""
    expected = "seen\nfirst one\nseen\nsecond two\nother\nc\n"
    assert run(tmp_path, text) == (0, expected, "")


def test_literal_match_keeps_the_loop_exits(tmp_path: Path, monkeypatch):
    """Only the inner scope exits disappear. The loop continues after a normal arm."""
    monkeypatch.setenv("CARNELIAN_PLAIN", "")
    text = """def main():
    total = 0
    for n in [0, 1, 2, 3]:
        match n:
            case 0:
                continue
            case 1:
                total += 10
            case 2:
                break
            case _:
                return
        total += 1
    print(total)
"""
    assert run(tmp_path, text) == (0, "11\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "match n" in rust and "0 => continue" in rust and "2 => break" in rust


def test_literal_match_only_from_a_match(tmp_path: Path, monkeypatch):
    """Strings and booleans can be patterns, but ordinary conditions keep their meaning."""
    monkeypatch.setenv("CARNELIAN_PLAIN", "")
    text = r"""def category(s: str) -> bool:
    match s:
        case "a\n" | "b":
            return True
        case "c":
            return False
        case _:
            return True


def count(ok: bool) -> int:
    match ok:
        case True:
            return 1
        case False:
            return 2


def plain(n: int) -> int:
    if n == 1:
        return 10
    elif n == 2:
        return 20
    return 30


def main():
    for word in ["a\n", "c", "more"]:
        print(plain(count(category(word))), len(word))
"""
    assert run(tmp_path, text) == (0, "10 2\n20 1\n10 4\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "match s" in rust and r'"a\n" | "b"' in rust
    assert "match ok" in rust and "match n" not in rust


@pytest.mark.parametrize("plain", ["", "cases", "all"])
def test_a_case_opens_what_it_checked_only_while_it_cannot_change(plain, monkeypatch):
    """A local cursor can keep the item, but a field borrow cannot cross a change to self."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    language = STEPS.parent / "language"
    fields = to_rust(language / "field_narrowing/main.crn")
    labels, change = fields.split("pub fn add_tag(", 1)
    assert ("crn::nothing(" in labels) == bool(plain)
    assert "crn::nothing(32)" in change

    unions = to_rust(language / "unions/main.crn")
    assert ("unreachable!()" in unions) == bool(plain)
    cursors = to_rust(language / "cursors/main.crn")
    local = cursors.split("pub fn turn_local(", 1)[1].split("pub fn turn_field(", 1)[0]
    assert ("while let Some(" in local) == (not plain)


@pytest.mark.parametrize("plain", ["", "last"])
def test_final_arms_give_values_unless_they_keep_a_local_open(plain, monkeypatch):
    """Only a return whose temporary borrow ends before the arm does must stay explicit."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    language = STEPS.parent / "language"
    unions = to_rust(language / "unions/main.crn")
    key, rest = unions.split("pub fn key(", 1)[1].split("pub fn same(", 1)
    assert ("return value.clone();" in key) == bool(plain)
    assert "return IntOrStr::Int(part.borrow().number)" in key
    assert ("return " in rest.split("pub fn next_id(", 1)[1].split("mod crn")[0]) == bool(plain)


@pytest.mark.parametrize("plain", ["", "loops", "all"])
def test_only_exclusive_items_can_share_a_mutable_list_borrow(plain, monkeypatch):
    """A second name may access the same list while one item changes."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    rust = to_rust(STEPS / "own_players.crn")
    heal, rest = rust.split("pub fn heal(", 1)[1].split("pub fn catch_up(", 1)
    catch_up = rest.split("pub fn main(", 1)[0]
    assert (".borrow_mut().iter_mut()" in heal) == (not plain)
    assert ("Item::new(" in heal) == bool(plain)
    assert "Item::new(" in catch_up
    assert ".iter_mut()" not in catch_up


@pytest.mark.parametrize("plain", ["", "all"])
def test_lists_used_only_once(tmp_path: Path, monkeypatch, plain):
    """Counting still evaluates each item, and joining keeps the separators around empty words."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = tmp_path / "once.crn"
    program.write_text(
        """def used(n: int) -> int:
    print(n)
    return 12 // n


def count(xs: view list[int]) -> int:
    return len([used(x) for x in xs if x in [1, 0, 3]])


def joined(xs: view list[str]) -> str:
    return ":".join([x for x in xs if x != "-"])


def main():
    print(joined(["", "-", "tea", ""]), joined(["-", "-"]))
    print(count([2, 1, 0, 3]))
""",
        encoding="utf-8",
    )
    rust = to_rust(program).split("pub fn main(", 1)[0]
    if not plain:
        assert ".count()" in rust and "join_text(" in rust
        assert "vec![" not in rust and "Vec::new()" not in rust
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program.name],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.stdout.splitlines() == [":tea: ", "1", "0"]
    assert ran.returncode != 0 and "once.crn:3: division by zero" in ran.stderr


@pytest.mark.parametrize("plain", ["", "all"])
def test_reductions_keep_their_loans_and_stops(plain, monkeypatch, tmp_path: Path):
    """A reduction reads a mutable view, and each checked arithmetic step keeps its line."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = tmp_path / "walk.crn"
    program.write_text(
        """def take(mutable values: view list[int]):
    print(min(values), sum(values), max(values))
    values.append(3)


def main():
    xs = [1, 2]
    take(xs)
    print(xs)
    out: list[int] = []
    for x in xs:
        out.append(len(out) if x > 1 else 0)
    print(out)
    print(any(x == 1 or xs[100] > 0 for x in xs))
    ys = [1, 9223372036854775807]
    print(sum([x + 1 for x in ys if x > 0]))
""",
        encoding="utf-8",
    )
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program.name],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.stdout.splitlines() == ["1 3 2", "[1, 2, 3]", "[0, 1, 2]", "True"]
    assert ran.returncode != 0
    assert "walk.crn:16" in ran.stderr and "does not fit" in ran.stderr


def test_owned_defaults_are_fresh(tmp_path: Path, fixed_folder: Path):
    """Each default value belongs to one object, including its nested lists."""
    program = tmp_path / "owned.crn"
    program.write_text(
        """class Point:
    x: int = 1


class Box:
    point: own Point = Point()
    items: own list[list[int]] = [[1]]
    more: own dict[str, int] | None = {"a": 1}


def grown(items: own list[int] = [1, 2 + 1]) -> list[int]:
    items.append(9)
    return items


def main():
    a = Box()
    b = Box()
    a.items[0].append(2)
    a.point.x = 3
    print(a.items, b.items, a.point.x, b.point.x, a.more == b.more)
    print(grown(), grown([5]), grown())
""",
        encoding="utf-8",
    )
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert ran.returncode == 0, ran.stderr
    said = ["[[1, 2]] [[1]] 3 1 True", "[1, 3, 9] [5, 9] [1, 3, 9]"]
    assert ran.stdout.splitlines() == said


def test_an_owner_cannot_take_a_shared_list(tmp_path: Path, fixed_folder: Path):
    """A list that another name still looks at later is not given away."""
    program = tmp_path / "aliases.crn"
    program.write_text(
        """def show(items: own list[int]):
    print(items)


def main():
    xs = [7]
    second = xs
    print(second)
    show(xs)
    print(second)
""",
        encoding="utf-8",
    )
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert ran.returncode != 0
    assert ran.stdout.splitlines() == ["[7]"]
    assert "aliases.crn:9: this is given away, and something else still has it" in ran.stderr


@pytest.mark.parametrize("plain", ["", "all"])
def test_enumerate_only_zips_stable_lists_from_small_constants(tmp_path: Path, monkeypatch, plain):
    """Counting can be implicit only while neither the list nor overflow is observable."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = tmp_path / "numbered.crn"
    program.write_text(
        """def report(items: list[str]) -> list[str]:
    lines: list[str] = []
    for i, item in enumerate(items, 1):
        lines.append(f"{i}:{item}")
    return lines


def grow(mutable items: list[str]):
    for i, item in enumerate(items):
        if i == 0:
            items.append("added")
        print(i, item)


def first(items: list[str], start: int) -> int:
    for i, item in enumerate(items, start):
        return i
    return -1


def main():
    items = ["a"]
    grow(items)
    print(report(items))
    print(first(items, 9223372036854775807))
""",
        encoding="utf-8",
    )
    rust = to_rust(program)
    report, rest = rust.split("pub fn grow(", 1)
    assert (".zip(" in report) == (not plain)
    if not plain:
        assert "(1_i64..)" in report and ".cloned()" not in report
        assert ".map(|(i, item)|" in report and ".collect()" in report
    assert ".zip(" not in rest.partition("pub fn main(")[0]
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program.name],
        capture_output=True,
        encoding="utf-8",
        cwd=tmp_path,
    )
    assert ran.stdout.splitlines() == ["0 a", "1 added", "['1:a', '2:added']"]
    assert ran.returncode != 0
    assert "numbered.crn:16: the result does not fit into int" in ran.stderr


def test_final_index_still_overflows_before_a_return(tmp_path: Path, fixed_folder: Path):
    """Even without a next iteration, computing the next index may stop the program."""
    program = tmp_path / "overflow.crn"
    program.write_text(
        """def first(items: list[int]) -> int:
    for at, item in enumerate(items, 9223372036854775807):
        return item
    return -1


def main():
    print(first([]))
    print(first([7]))
""",
        encoding="utf-8",
    )
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert ran.returncode != 0
    assert ran.stdout.splitlines() == ["-1"]
    assert "overflow.crn:2: the result does not fit into int" in ran.stderr


def test_rust_lines_distinguish_read_errors_from_eof(tmp_path: Path):
    """A failed item reaches except rather than ending the iteration normally."""
    source = (STEPS / "file_lines.crn").read_text(encoding="utf-8")
    source += """

def main() raise IoError:
    print(lines("good") or raise)
    try:
        print(lines("bad"))
    except IoError:
        print("read failed")
"""
    (tmp_path / "good").write_bytes(b"tea\n\ncoffee")
    (tmp_path / "bad").write_bytes(b"tea\n\xff\ncoffee")
    (tmp_path / "lines.crn").write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "lines.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == ["['tea', '', 'coffee']", "read failed"]


def test_a_generic_writer_can_be_lent_twice(tmp_path: Path):
    """Forwarding a mutable writer lends the same file or class instance each time."""
    source = (STEPS / "writers.crn").read_text(encoding="utf-8")
    counter = (STEPS / "counter.crn").read_text(encoding="utf-8")
    source = source.replace("from rust.std.io", "from rust.std.fs import File\nfrom rust.std.io")
    source += "\n\nclass Counter" + counter.split("class Counter", 1)[1]
    source += """

def main() raise IoError:
    out = File.create("result.txt") or raise
    relay(out) or raise
    one(out) or raise
    counter = Counter()
    same = counter
    relay(counter) or raise
    relay(counter) or raise
    print(counter.count, same.count)
    relay(counter) or raise
    print(same.count)
"""
    (tmp_path / "writers.crn").write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "writers.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.returncode == 0, ran.stderr
    assert (tmp_path / "result.txt").read_bytes() == b"tea\ntea\ntea\n"
    assert ran.stdout.splitlines() == ["16 16", "24"]


def test_rust_writes_through_the_same_counter(tmp_path: Path):
    """The mutable Write receiver changes the object held by its caller."""
    source = (STEPS / "counter.crn").read_text(encoding="utf-8")
    source += """

def main() raise IoError:
    counter = Counter()
    count_into(counter) or raise
    print(counter.count)
    counter.write_all(b"coffee") or raise
    print(counter.count)
"""
    program = tmp_path / "count.crn"
    program.write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == ["1", "4", "10"]


def test_a_crate_iterator_releases_its_source_after_break(tmp_path: Path):
    """A list of matches borrows text, and a path can be changed after its first part."""
    source = (STEPS / "crate_loans.crn").read_text(encoding="utf-8")
    source = source.replace("from rust.regex", "from rust.std.path import PathBuf\nfrom rust.regex")
    source += """

def main():
    print(words("a b"), first("milk 2"))
    path = PathBuf()
    path.push("tea")
    for part in path.iter():
        print(part.len())
        break
    path.push("cup")
    print(path.into_os_string().len())
"""
    (tmp_path / "loan.crn").write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "loan.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout.splitlines() == ["['a', 'b'] milk", "3", "7"]


def test_extension_receiver_is_a_value(tmp_path: Path):
    """A bool receiver can select a branch and be passed to another function."""
    source = """def word(flag: bool) -> str:
    return "yes" if flag else "no"


implement bool:
    def label(self, this: str) -> str:
        return word(self) if self else this


def main():
    print(True.label("off"), False.label("off"))
"""
    (tmp_path / "switch.crn").write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "switch.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert (ran.returncode, ran.stdout) == (0, "yes off\n"), ran.stderr


ASSERTS = """
class Point:
    x: int


def check(which: int, n: int, xs: list[int], p: Point, word: str):
    if which == 0:
        assert n > 5
    elif which == 1:
        assert n in xs
    elif which == 2:
        assert n not in [n, 2]
    elif which == 3:
        assert p == Point(4)
    elif which == 4:
        assert word == "{b}"
    elif which == 5:
        assert word == "b", "words {" + word
    elif which == 6:
        assert n > 9 and n > 0
    elif which == 7:
        assert not xs


def main():
    check(WHICH, 3, [1, 2], Point(3), "a")
"""


def test_an_assert_shows_what_it_compared(tmp_path: Path, fixed_folder: Path):
    program = tmp_path / "asserts.crn"

    said = []
    for which in range(8):
        program.write_text(ASSERTS.replace("WHICH", str(which)), encoding="utf-8")
        ran = subprocess.run(
            [sys.executable, "-m", "carnelian", "run", program],
            capture_output=True,
            encoding="utf-8",
            cwd=fixed_folder,
            check=False,
        )
        assert ran.returncode != 0
        said.append(ran.stderr.rpartition("asserts.crn:")[2].splitlines())

    assert said == [
        ["8: assert n > 5", "  left = 3, right = 5"],
        ["10: assert n in xs", "  left = 3, right = [1, 2]"],
        ["12: assert n not in [n, 2]", "  left = 3, right = [3, 2]"],
        ["14: assert p == Point(4)", "  left = Point(x=3), right = Point(x=4)"],
        ['16: assert word == "{b}"', "  left = 'a', right = '{b}'"],
        ["18: words {a"],
        ["20: assert n > 9 and n > 0"],
        ["22: assert not xs"],
    ]


@pytest.mark.parametrize(
    ("library", "program", "output"),
    [
        (
            "class Player:\n    hits: list[int]\n",
            """from .model import Player


def main():
    a = Player([1])
    b = clone(a)
    b.hits.append(2)
    print(a.hits, b.hits)
""",
            "[1] [1, 2]\n",
        ),
        (
            "def copied[T](x: T) -> T:\n    return clone(x)\n",
            """from .model import copied


def via[U](x: U) -> U:
    return copied(x)


def main():
    a = [[1]]
    b = via(a)
    b[0].append(2)
    print(a, b)
""",
            "[[1]] [[1, 2]]\n",
        ),
        (
            "trait Count:\n    def value(self) -> int\n    def increase(mutable self)\n",
            """from .model import Count


class Score(Count):
    n: int

    def value(self) -> int:
        return self.n

    def increase(mutable self):
        self.n += 1


def show(a: any Count):
    b = clone(a)
    b.increase()
    print(a.value(), b.value())


def main():
    show(Score(1))
""",
            "1 2\n",
        ),
    ],
    ids=["class", "generic", "trait"],
)
def test_clone_across_files(tmp_path: Path, library, program, output):
    """A copy made from another file is independent of its source."""
    assert across_files(tmp_path, library, program) == output


def across_files(tmp_path: Path, library: str, program: str) -> str:
    """Runs a program that imports a second file."""
    (tmp_path / "model.crn").write_text(library, encoding="utf-8")
    (tmp_path / "main.crn").write_text(program, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "main.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert ran.returncode == 0, ran.stderr
    return ran.stdout


def test_private_generic_field_is_shown_across_files(tmp_path: Path):
    """The reader lends the field until its value has been written."""
    model = "class Item[T]:\n    value: T\n    _tag: bytes = b'hi'\n"
    main = "from .model import Item\n\n\ndef main():\n    print(Item(1))\n"
    assert across_files(tmp_path, model, main) == "Item(value=1, _tag=b'hi')\n"


def test_parse_error_across_files(tmp_path: Path):
    """Both a lone parse error and one of several reach a handler in another file."""
    model = """class Item:
    value: int

    @staticmethod
    def parse(text: str) -> int raise ParseError:
        return int(text) or raise

    @staticmethod
    def read(text: str) -> int raise ParseError, IoError:
        return Item.parse(text) or raise
"""
    main = """from .model import Item


class Other(Exception):
    pass


def relay(text: str) -> int raise ParseError, Other:
    try:
        return Item.read(text) or raise
    except IoError:
        return -1
    except ParseError:
        return Item.parse("4") or raise


def main():
    print(relay("hello") or stop)
    try:
        print(Item.parse("bad") or raise)
    except ParseError as error:
        print(error)
"""
    assert across_files(tmp_path, model, main) == '4\n"bad" is no int\n'


def test_pointer_constants_need_no_thread_destructor(tmp_path: Path):
    """A thread can exit without the GIL while Python still holds a shared value."""
    source = tmp_path / "constant.crn"
    source.write_text(
        """VALUES = [1, 2]


def main():
    rust:
        fn needs_drop<T>(_: &T) -> bool { std::mem::needs_drop::<T>() }
        assert!(!VALUES.with(needs_drop));
""",
        encoding="utf-8",
    )
    subprocess.run(
        [sys.executable, "-m", "carnelian", "run", source],
        cwd=tmp_path,
        check=True,
    )


def test_stored_composite_captures(tmp_path: Path):
    """Both forms of callback retain enum values and the original handles inside composites."""
    code = """class Count(Exception):
    n: int


class Box:
    n: int


enum Op:
    Eq(s: str)
    Any


enum Source:
    List(xs: list[int])
    Object(box: Box)


def make(op: Op) -> (str) -> bool:
    def test(x: str) -> bool:
        match op:
            case Op.Eq(s):
                return x == s
            case Op.Any:
                return True
    return test


def read(src: Source) -> () -> int:
    def get() -> int:
        match src:
            case Source.List(xs):
                return len(xs)
            case Source.Object(box):
                return box.n
    return get


def total(pair: tuple[list[int], int], err: Count | None) -> () -> int:
    return lambda: len(pair[0]) + pair[1] + (0 if err is None else err.n)


def main():
    match_tea = make(Op.Eq("tea"))
    print(match_tea("tea"), match_tea("milk"))
    xs = [1]
    box = Box(3)
    length = read(Source.List(xs))
    number = read(Source.Object(box))
    size = total((xs, 2), Count(5))
    print(length(), number(), size())
    xs.append(4)
    box.n = 8
    print(length(), number(), size())
"""
    assert run(tmp_path, code) == (0, "True False\n1 3 8\n2 8 9\n", "")
    changed = code.replace("    return get", "    src = Source.List([1])\n    return get")
    status, _, error = run(tmp_path, changed)
    assert status == 1 and "a stored function" in error and "`src`" in error


@pytest.mark.parametrize("replacement", ["seen = []", "if seen:\n        seen = []"])
def test_rebinding_a_stored_capture_is_refused(tmp_path: Path, replacement: str):
    """Replacing the captured list would leave the stored function with a stale object."""
    program = f"""def main():
    runs: list[() -> int] = []
    seen = [1]
    runs.append(lambda: len(seen))
    {replacement}
    print(runs[0]())
"""
    file = tmp_path / "replaced.crn"
    file.write_text(program, encoding="utf-8")
    checked = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", file],
        capture_output=True,
        encoding="utf-8",
    )
    assert checked.returncode == 1
    assert "a stored function" in checked.stderr and "`seen`" in checked.stderr
    assert "def make(seen: list[int])" in checked.stderr


RAW = """def items(data: own bytes) -> own list[u8]:
    rust:
        data


def main():
    print(items(b"ab"))
"""


def test_rust_gets_what_is_handed_over_as_it_comes(tmp_path: Path, fixed_folder: Path):
    """An `own` parameter is the thing itself in lines of Rust."""
    program = tmp_path / "raw.crn"
    program.write_text(RAW, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert (ran.returncode, ran.stdout) == (0, "[97, 98]\n"), ran.stderr


GOING = """
def grow(mutable d: dict[int, int], key: int) -> int:
    d[key + 10] = 0
    return key


def main():
    d = {1: 1, 2: 2}
    s = {1, 2}
    LOOP
    print("behind", len(d), len(s))
"""

# Each changes what it goes through.
LOOPS = [
    "for key in d: print(key); d[key + 10] = 0",
    "for key in d: print(key); d.pop(3 - key)",
    "for key in d: print(key); d.clear()",
    "for key in d: print(key); grow(d, key)",
    "for key, value in d.items(): print(key); d[key + 10] = 0",
    "for value in d.values(): print(value); d[value + 10] = 0",
    "for i, key in enumerate(d): print(i, key); d[key + 10] = 0",
    "for key, one in zip(d, s): print(key); d[key + 10] = 0",
    "print([grow(d, key) for key in d])",
    "for one in s: print(one); s.add(one + 10)",
    "for one in s: print(one); s.remove(3 - one)",
]


def as_lines(loop: str) -> str:
    """A loop with what it does in lines of its own."""
    head, *does = loop.replace(": print", "; print").split("; ")
    return "\n        ".join([head + ":", *does]) if does else head


@pytest.mark.parametrize("loop", LOOPS, ids=range(len(LOOPS)))
def test_a_loop_stops_when_entries_come_or_go(loop: str, tmp_path: Path, fixed_folder: Path):
    text = GOING.replace("LOOP", as_lines(loop))
    program = tmp_path / "going.crn"
    program.write_text(text, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )

    said = io.StringIO()
    with contextlib.redirect_stdout(said), pytest.raises(RuntimeError, match="during iteration"):
        as_python(text).main()
    assert ran.returncode != 0
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
    assert "going.crn:10: this changed its size while a loop goes through it" in ran.stderr


MODEL = """
class Node:
    name: str
    next: list[Node]
"""

FAR_ROUNDS = """
from .model import Node


class Team:
    lead: Node
    teams: dict[str, Team]


def main():
    a = Node("a", [])
    a.next.append(a)
    print(a.next, a)
    team = Team(a, {})
    team.teams["me"] = team
    print(team.teams)
"""


def test_an_object_of_another_file_is_written_once(tmp_path: Path, fixed_folder: Path):
    (tmp_path / "model.crn").write_text(MODEL, encoding="utf-8")
    program = tmp_path / "rounds.crn"
    program.write_text(FAR_ROUNDS, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert ran.stdout.splitlines() == [
        "[Node(name='a', next=[...])] Node(name='a', next=[...])",
        "{'me': Team(lead=Node(name='a', next=[...]), teams={...})}",
    ], ran.stderr


MOVED = """def drop_first(mutable rows: list[own list[int]]):
    rows.pop(0)


def main():
    rows: list[own list[int]] = [[1], [2], [3]]
    row = rows[1]
    drop_first(rows)
    row.append(5)
    print(rows)
"""


def test_a_name_for_what_would_move_stops(tmp_path: Path, fixed_folder: Path):
    """Moving what a name stands for stops at that line, and never lets it mean something else."""
    program = tmp_path / "moved.crn"
    program.write_text(MOVED, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert (ran.returncode != 0, ran.stdout) == (True, ""), ran.stderr
    assert "moved.crn:2: this would move what a name still stands for" in ran.stderr


@pytest.mark.parametrize(
    ("collection", "action"),
    [
        ("view list[own Player]", "xs.reverse()"),
        ("list[own Player]", "xs.reverse()"),
        ("view list[own Player]", "xs.pop(0)"),
        ("view list[own Player]", "xs.insert(0, Player(9))"),
        ("view list[own Player]", "xs[0] = Player(9)"),
        ("view list[Player]", "xs.reverse()"),
        ("view list[Player]", "xs[0] = Player(9)"),
    ],
)
def test_a_loan_cannot_redirect_a_name(tmp_path: Path, fixed_folder: Path, collection, action):
    """Lending a collection preserves the identity of a live item or stops the program."""
    program = tmp_path / "moved.crn"
    source = f"""class Player:
    hp: int


def move(mutable xs: {collection}):
    {action}


def main():
    a: list[own Player] = [Player(5), Player(2)]
    p = a[0]
    move(a)
    print(p.hp)
"""
    program.write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    if not ran.returncode:
        assert ran.stdout.splitlines() == ["5"]
    else:
        assert not ran.stdout
        assert "this would move what a name still stands for" in ran.stderr


@pytest.mark.parametrize(
    ("name", "action"),
    [
        ("team.all[0]", "team.all.pop(0)"),
        ("team.all[1].at", "team.all.pop(0)"),
        ("team.all[1].at", "for one in team.all:\n        one.at = Spot(9)"),
        ("team.all[0].at", "all = team.all\n    all.reverse()"),
        ("team.best", "team.best = Player(9, Spot(9))"),
        ("team.best.at", "team.best.at = Spot(9)"),
        ("team.named['a']", "team.named.pop('a')"),
        ("team.named['a'].at", "team.named['a'] = Player(9, Spot(9))"),
    ],
    ids=["item", "in_item", "each", "other_name", "field", "in_field", "entry", "in_entry"],
)
@pytest.mark.parametrize(
    "call",
    [
        "move(team)",
        "hand_on(team)",
        "move(teams[0])",
        "after(team.best, team)",
        "coach.move(team)",
        "coach.after(team.best, team)",
        "coach.hand_on(team.best, team)",
    ],
    ids=["call", "through", "item", "after", "method", "method_after", "method_through"],
)
def test_a_loan_of_an_object_cannot_redirect_a_name(
    tmp_path: Path, fixed_folder: Path, name, action, call
):
    """No function moves what its caller has a name for, however deep in the object that stands."""
    program = tmp_path / "moved.crn"
    source = f"""class Spot:
    x: int


class Player:
    hp: int
    at: own Spot


class Team:
    all: own list[own Player]
    named: own dict[str, own Player]
    best: own Player


def move(mutable team: view Team):
    {action}


def hand_on(mutable team: view Team):
    move(team)


def after(player: view Player, mutable team: view Team):
    {action}


class Coach:
    name: str

    def move(self, mutable team: view Team):
        {action.replace("    ", "        ")}

    def after(self, player: view Player, mutable team: view Team):
        {action.replace("    ", "        ")}

    def hand_on(self, player: view Player, mutable team: view Team):
        after(player, team)


def main():
    all: list[own Player] = [Player(1, Spot(1)), Player(2, Spot(2))]
    teams: list[own Team] = [Team(all, {{'a': Player(3, Spot(3))}}, Player(4, Spot(4)))]
    team, coach = teams[0], Coach('ann')
    held = {name}
    {call}
    print(held)
"""
    program.write_text(source, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert ran.returncode and not ran.stdout
    assert "this would move what a name still stands for" in ran.stderr


def test_clearing_an_occupied_field_stops_at_the_assignment(fixed_folder: Path):
    """A name for an owned item keeps the optional field in place."""
    program = STEPS / "stops/clear_members.crn"
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", program],
        capture_output=True,
        encoding="utf-8",
        cwd=fixed_folder,
        check=False,
    )
    assert (ran.returncode != 0, ran.stdout) == (True, ""), ran.stderr
    assert "clear_members.crn:15: this would move what a name still stands for" in ran.stderr


def test_optional_ownership_is_inside_the_option():
    """The same Rust data type appears in the field, parameter and return type."""
    rust = to_rust(STEPS / "own_maybe.crn")
    for name, ty in [
        ("members", "Vec<Player>"),
        ("team", "Vec<PlayerRef>"),
        ("scores", "carnelian_std::Dict<String, i64>"),
        ("lead", "Player"),
    ]:
        assert f"{name}: Option<{ty}>" in rust
        assert f": Option<{ty}>) -> Option<{ty}>" in rust


def test_only_shared_optional_values_need_handles():
    """Passing a fresh option straight on keeps the owned representation."""
    rust = to_rust(STEPS / "fresh_option.crn")
    functions = rust.split("pub fn more()", 1)[1].split("pub fn main()", 1)[0]
    assert "Option<Row>" in functions
    assert "RowRef" not in functions
    assert "crn::shared" not in functions and "crn::take_shared" not in functions


def test_optional_values_go_straight_to_their_destination():
    """An optional list item, field or default needs no pointer conversion after construction."""
    rust = to_rust(STEPS / "optional_destinations.crn")
    functions = rust.split("pub fn plain()", 1)[1].split("mod crn", 1)[0]
    assert "Vec<SpotRef>" in functions and "Vec<Option<SpotRef>>" in functions
    assert "Option<Spot>" not in functions
    assert ".map(" not in functions


@pytest.mark.parametrize("plain", ["", "all"])
def test_extensions_error_sets_and_callback_names(plain: str, monkeypatch):
    """Only read-only text extensions use str; shared error sets and callbacks get names."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    language = STEPS.parent / "language"
    text = to_rust(language / "added/main.crn")
    assert ("impl StrMethods for str {" in text) == (not plain)
    assert "impl Shape for String" in text

    errors = to_rust(language / "errors/main.crn")
    assert ("impl From<LoadPortError> for EverythingError" in errors) == (not plain)
    assert ("load_port(path)?" in errors) == (not plain)

    callbacks = to_rust(language / "callbacks/main.crn")
    assert ("pub run: Callback" in callbacks) == (not plain)
    assert ("Vec<Callback" in callbacks) == (not plain)
    decorated = to_rust(language / "decorators/main.crn")
    assert ("static WRAPPED: Callback" in decorated) == (not plain)
