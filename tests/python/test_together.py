"""Results, errors and shared access in a together block."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_run import run


def test_threads_prepare_before_launch(tmp_path: Path):
    """Defaults run on the caller, and borrowed data remains available after joining."""
    program = """def mark(n: int) -> int:
    print(n)
    return n


def total(xs: view list[int], add: int = mark(2)) -> int:
    return sum(xs) + add


def pair(items: list[int]):
    together:
        a = total(items, mark(1))
        b = total(items)
    print(a, b, items)


def main():
    pair([3, 5])
    print([mark(x) together for x in range(0)])
"""
    assert run(tmp_path, program) == (0, "1\n2\n9 10 [3, 5]\n[]\n", "")


def test_comprehension_results_follow_input(tmp_path: Path):
    """Both schedulers retain the source order of the selected bindings."""
    program = """def square(x: int) -> int:
    return x * x


async def twice(x: int) -> int:
    return x + x


async def main():
    print([square(i) together for i in range(6) if i % 2 == 0])
    print([await twice(i) together for i in range(4)])
"""
    assert run(tmp_path, program) == (0, "[0, 4, 16]\n[0, 2, 4, 6]\n", "")


def test_jobs_keep_the_error_of_each_call(tmp_path: Path):
    """Errors in the argument and in the outer call take different paths after joining."""
    program = """class Empty(Exception):
    pass


def size(s: str) -> int raise Empty:
    if s == "":
        raise Empty()
    return len(s)


def lengths(paths: list[str]) -> list[int] raise IoError, Empty:
    return [size(read_text(p) or raise) or raise together for p in paths]


def main():
    write_text("full.txt", "abc") or stop
    write_text("empty.txt", "") or stop
    print([size(s) together for s in ["one", "two"]] or stop)
    print([size(s) or stop together for s in ["ok"]])
    for path in ["full.txt", "empty.txt", "missing.txt"]:
        try:
            print(lengths([path]))
        except Empty:
            print("empty")
        except IoError:
            print("missing")
"""
    assert run(tmp_path, program) == (0, "[3, 3]\n[2]\n[3]\nempty\nmissing\n", "")


def test_jobs_keep_imported_errors(tmp_path: Path):
    """A parse error can originate in a different module from the read error."""
    source = "def number(s: str) -> int raise ParseError:\n    return int(s) or raise\n"
    (tmp_path / "reading.crn").write_text(source, encoding="utf-8")
    program = """from .reading import number


def load(paths: list[str]) -> list[int] raise IoError, ParseError:
    return [number(read_text(p) or raise) or raise together for p in paths]


def main():
    write_text("data.txt", "bad") or stop
    try:
        print(load(["data.txt"]))
    except ParseError:
        print("bad number")
    except IoError:
        print("missing")
"""
    assert run(tmp_path, program) == (0, "bad number\n", "")


def test_waiting_together(tmp_path: Path):
    """An outer handler cancels a pending computation and sees the original error."""
    program = """from rust.std.time import Duration
from rust.tokio.time import sleep


async def delayed() -> int:
    print("waiting")
    try:
        await sleep(Duration.from_millis(1000))
        print("finished")
        return 1
    finally:
        print("cleanup")


async def read(text: str) -> int raise ParseError:
    await sleep(Duration.from_millis(10))
    return int(text) or raise


async def pair(text: str) -> tuple[int, int] raise ParseError:
    together:
        first: int = await read(text) or raise
        second = await read("4") or raise
    return first, second


async def announce():
    print("start")


async def main():
    together:
        a, b = await pair("3") or stop
        await announce()
    print(a, b)
    try:
        together:
            x = await delayed()
            y = await read("bad")
        print(x, y)
    except ParseError:
        print("caught")
"""
    assert run(tmp_path, program) == (0, "start\n3 4\nwaiting\ncleanup\ncaught\n", "")


def test_a_stop_while_waiting(tmp_path: Path):
    """A stopped computation keeps its own line and prints one traceback."""
    program = """async def lookup(xs: list[int]) -> int:
    return xs[1]


async def main():
    together:
        a = await lookup([1, 2])
        b = await lookup([])
    print(a, b)
"""
    status, output, error = run(tmp_path, program)
    assert status and not output
    assert error.count("Traceback") == 1 and "main.crn:8, in main" in error, error
    assert "main.crn:2: there is no item 1" in error


@pytest.mark.parametrize(
    ("body", "message"),
    [
        ("old = await read(items)", "already has a value"),
        (
            "x = await read(items)\n        y = await read([x])",
            "not available until the block ends",
        ),
        ("a = await read(items)\n        b = len(items)", "two `together` blocks"),
        ("if items:\n            print(items)", "put this in a function"),
        ("return", "put this in a function"),
        ("await grow(items)\n        n = await read(items)", "both use `items`"),
        ("await grow(items)\n        await grow(items)", "both use `items`"),
    ],
)
def test_independent_lines(tmp_path: Path, body: str, message: str):
    """A line can neither depend on a sibling nor race with it."""
    text = f"""async def read(xs: list[int]) -> int:
    return len(xs)


async def grow(mutable xs: list[int]):
    xs.append(1)


async def main():
    old = 1
    items = [3]
    together:
        {body}
"""
    (tmp_path / "check.crn").write_text(text, encoding="utf-8")
    checked = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", "check.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
    )
    assert checked.returncode == 1 and message in checked.stderr, checked.stderr


@pytest.mark.parametrize("plain", ["", "all"])
def test_several_errors_pass_through_a_call_that_can_be_cancelled(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plain: str
):
    """A whole set of errors goes on to the caller, in every way to write that."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    program = """class Lost(Exception):
    message: str


class Late(Exception):
    message: str


async def inner(n: int) -> int raise Lost, Late:
    if n == 1:
        raise Lost("one")
    if n == 2:
        raise Late("two")
    return n


async def outer(n: int) -> int raise Lost, Late:
    return await inner(n) or raise


async def run(n: int) -> str:
    try:
        together:
            a = await outer(n)
            b = await outer(0)
        return f"{a} {b}"
    except Lost as e:
        return f"lost {e}"
    except Late as e:
        return f"late {e}"


async def main():
    for n in range(4):
        print(await run(n))
"""
    assert run(tmp_path, program) == (0, "0 0\nlost one\nlate two\n3 0\n", "")
