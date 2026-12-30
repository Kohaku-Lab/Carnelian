"""What runs without the GIL: plain data goes in and comes out, over pointers of one thread."""

import subprocess
import sys
from pathlib import Path

import pytest
from crates import build, to_rust

PROGRAM = """
export total, echo, second, pick, grow, count, squares, largest, table to python
export numbers, stopping, sets, either, both, kept, maybe, short, asked to python


SEP = ","


def parts(text: str) -> list[int] raise ParseError:
    out: list[int] = []
    for one in text.split(SEP):
        out.append(int(one) or raise)
    return out


def total(rows: list[list[int]]) -> int:
    n = 0
    for row in rows:
        for one in row:
            n += one
    return n


def echo(xs: list[int]) -> list[int]:
    for _x in xs:
        pass
    return xs


def second(rows: list[list[int]]) -> list[int]:
    for _r in rows:
        pass
    return rows[1]


def pick(rows: list[list[int]]) -> list[list[int]]:
    out: list[list[int]] = []
    for row in rows:
        out.append(row)
        out.append(row)
    out.append([7])
    return out


def grow(mutable xs: list[int], n: int) -> list[int]:
    for i in range(n):
        xs.append(i)
    return xs


def count(words: dict[str, int], more: set[str]) -> dict[str, int]:
    out: dict[str, int] = {}
    for word, n in words.items():
        out[word] = n + len(more)
    return out


def squares(n: int) -> int:
    xs = [i * i for i in range(n)]
    ys = xs
    ys.append(1)
    return sum(xs)


def largest(xs: own list[int], ys: view list[int]) -> int:
    best = 0
    for x in xs:
        if x > best:
            best = x
    for y in ys:
        if y > best:
            best = y
    return best


def table(n: int) -> dict[str, list[int]]:
    row = [n]
    out: dict[str, list[int]] = {}
    for i in range(n):
        out[str(i)] = row
    return out


def numbers(text: str) -> list[int] raise ParseError:
    return parts(text) or raise


def both(text: str, rows: list[list[int]]) -> tuple[int, list[int]]:
    n = 0
    for row in rows:
        n += len(row)
    return n + len(text), rows[0]


def kept(n: int) -> int:
    return n + 1


def maybe(xs: list[int] | None) -> list[int] | None:
    for _i in range(3):
        pass
    return xs


def short(a: int, b: int) -> int:
    return a + b


def asked(text: str, n: int) -> str:
    out = text
    for _i in range(n):
        out += "!"
    return out


def stopping(mutable xs: list[int], at: int) -> int:
    for i in range(3):
        xs.append(i)
    return xs[at]


def sets(mutable found: set[str], mutable by: dict[str, int], word: str):
    for _i in range(1):
        pass
    found.add(word)
    by[word] = len(found)


def either(path: str, text: str) -> list[int] raise IoError, ParseError:
    if path != "":
        read_text(path) or raise
    return parts(text) or raise
"""

# Each line stops where something else comes out. Numbers go through the arguments first.
CALLS = """
fn main() {
    let rows = || vec![vec![1], vec![2, 3]];
    assert_eq!(detached::total(rows()), 6);

    // The same container has the number of the first one, and nothing in it.
    assert_eq!(detached::echo(vec![1]), (vec![], vec![(1, 0)]));
    assert_eq!(detached::second(rows()), (vec![], vec![(3, 2)]));
    let again = vec![(4, 1), (5, 1), (6, 2), (7, 2)];
    assert_eq!(detached::pick(rows()), (vec![vec![], vec![], vec![], vec![], vec![7]], again));
    assert_eq!(detached::both("ab".to_owned(), rows()), ((5, vec![]), vec![(3, 1)]));
    assert_eq!(detached::maybe(None), (None, vec![]));
    assert_eq!(detached::maybe(Some(vec![1])), (Some(vec![]), vec![(1, 0)]));

    let (made, again) = detached::table(3);
    let made: Vec<_> = made.into_iter().collect();
    let expected = [("0", vec![3]), ("1", vec![]), ("2", vec![])];
    assert_eq!(made, expected.map(|(key, row)| (key.to_owned(), row)));
    assert_eq!(again, [(2, 1), (3, 1)]);

    // Something new has no other name.
    let words = [("a".to_owned(), 1)].into_iter().collect();
    let (counted, again) = detached::count(words, ["x".to_owned()].into_iter().collect());
    let counted: Vec<_> = counted.into_iter().collect();
    assert_eq!((counted, again), (vec![("a".to_owned(), 2)], vec![]));
    assert_eq!(detached::squares(4), 15);
    assert_eq!(detached::largest(vec![1, 9], vec![4]), 9);
    assert_eq!(detached::asked("a".to_owned(), 2), "a!!");

    // What changes comes back, also after a stop in the middle.
    let mut items = vec![5];
    assert_eq!(detached::grow(&mut items, 2), (vec![], vec![(1, 0)]));
    assert_eq!(items, [5, 0, 1]);
    assert_eq!(detached::stopping(&mut items, 0), 5);
    let stopped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        detached::stopping(&mut items, 99)
    }));
    assert!(stopped.is_err());
    assert_eq!(items, [5, 0, 1, 0, 1, 2, 0, 1, 2]);

    let mut found = carnelian_std::Set::new();
    let mut by = carnelian_std::Dict::new();
    detached::sets(&mut found, &mut by, "w".to_owned());
    assert_eq!((found.len(), by.get("w")), (1, Some(&1)));

    // Errors have the types that the file shows.
    assert_eq!(detached::numbers("1,2".to_owned()).unwrap(), [1, 2]);
    let wrong: crn::ParseError = detached::numbers("1,x".to_owned()).unwrap_err();
    assert_eq!(wrong.to_string(), numbers("1,x").unwrap_err().to_string());
    let missing = detached::either("no such file".to_owned(), String::new());
    let missing: EitherError = missing.unwrap_err();
    assert!(matches!(missing, EitherError::IoError(_)));
    let wrong = detached::either(String::new(), "x".to_owned()).unwrap_err();
    assert!(matches!(wrong, EitherError::ParseError(_)));

    // Everything can go to another thread.
    let there = std::thread::spawn(move || detached::pick(rows())).join().unwrap();
    assert_eq!(there.0.len(), 5);
    println!("done");
}
"""


@pytest.fixture(autouse=True)
def new_printing(monkeypatch: pytest.MonkeyPatch):
    """Only this way of writing Rust has functions without the GIL."""
    monkeypatch.setenv("CARNELIAN_STEPS", "1")
    monkeypatch.setenv("CARNELIAN_FORM", "1")


def without_python(source: Path) -> str:
    """The Rust of a file with what runs without the GIL, and without its binding."""
    rust = to_rust(source).split("/// The module that Python imports", maxsplit=1)[0]
    binding = rust.find('#[cfg(feature = "python")]\npub mod python')
    rust = rust if binding < 0 else rust[:binding]
    return rust.replace('#[cfg(feature = "python")]\nmod detached', "mod detached")


def test_data_goes_in_and_comes_out(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text(PROGRAM, encoding="utf-8")
    rust = without_python(source)
    assert "mod detached" in rust
    assert "shared::python" not in rust.split("mod detached")[1]

    # What the binding alone would call is not used here.
    program = "#![allow(dead_code, unexpected_cfgs, unused_imports)]\n" + rust + CALLS
    made = build("detached", {"calls": program})["calls"]
    ran = subprocess.run([made], capture_output=True, encoding="utf-8", check=False)
    assert (ran.returncode, ran.stdout) == (0, "done\n"), ran.stderr


def test_only_long_ones_go_there(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text(PROGRAM, encoding="utf-8")
    there = to_rust(source).split("mod detached")[1].split("mod inside")[0]
    assert "pub fn total(" in there
    assert "pub fn short(" not in there and "pub fn kept(" not in there


KEPT = {
    "uses a shared object": """
class Player:
    hp: int

def f(n: int) -> int:
    return Player(n).hp
""",
    "has lines of Rust": """
def inner() -> int:
    rust:
        8

def f(n: int) -> int:
    return n + inner()
""",
    "reads `ROWS`, which is made with shared containers": """
ROWS = [1, 2]

def f(n: int) -> int:
    return n + ROWS[0]
""",
    "has containers inside of the `own` `rows`": """
def f(rows: own list[list[int]]) -> int:
    return len(rows)
""",
    "may raise `Late`, which holds its cause": """
class Late(Exception):
    seconds: int

def inner(n: int) -> int raise Late:
    if n > 1:
        raise Late(n)
    return n

def f(n: int) -> int raise Late:
    return inner(n) or raise
""",
    "uses a function as a value": """
def f(n: int) -> int:
    add = lambda m: m + n
    return add(n)
""",
}


@pytest.mark.parametrize("why", KEPT)
def test_a_request_that_cannot_be_met(why: str, tmp_path: Path):
    source = tmp_path / "main.crn"
    names = "f, Late" if "Late" in why else "f"
    for asked in ("", "(release_gil=True)"):
        source.write_text(f"export {names} to python{asked}\n{KEPT[why]}", encoding="utf-8")
        command = [sys.executable, "-m", "carnelian", "build", source]
        made = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)

        # Nobody asked, so it stays with the GIL. Otherwise the message says what rules it out.
        if not asked:
            assert made.returncode == 0, made.stderr
            assert "mod detached" not in made.stdout
        else:
            assert made.returncode != 0
            assert "`f` " in made.stderr and "needs Python's GIL" in made.stderr
            assert why in made.stderr
