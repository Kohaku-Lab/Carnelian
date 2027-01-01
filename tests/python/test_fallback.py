"""Fallback is a try expression. Compare it to the corresponding statements."""

from pathlib import Path

import pytest
from test_examples import carnelian

COMMON = """from std.fs import remove_file


class Missing(Exception):
    pass


def read(text: str) -> int raise Missing:
    print("read", repr(text))
    return int(text) or raise Missing("bad number")


def fallback() -> int:
    print("default")
    return 7


def maybe(text: str) -> int | None raise Missing:
    if text == "":
        return None
    return read(text) or raise


def save(path: str) -> int raise IoError, Missing:
    with (open(path, "w") or raise) as file:
        file.write("saved") or raise
        return read("bad") or raise
"""

SHORT = """

def pair(a: str, b: str) -> int:
    return read(a) + read(b) fallback fallback()


def first(a: str, b: str) -> int raise Missing:
    return read(a) fallback read(b) or raise


def main():
    for text in ["0", "", "x"]:
        print(maybe(text) fallback fallback())
        print(pair(text, "1"), pair("0", text))
        print(read(text) fallback read("bad") fallback 9)
        try:
            print(first(text, "bad"))
        except Missing:
            print("both failed")
    print(save("out") fallback len(read_text("out")) or stop)
    remove_file("out") fallback pass
    remove_file("out") fallback pass
"""

LONG = """

def pair(a: str, b: str) -> int:
    try:
        return read(a) + read(b)
    except Exception:
        return fallback()


def first(a: str, b: str) -> int raise Missing:
    try:
        return read(a)
    except Exception:
        return read(b) or raise


def main():
    for text in ["0", "", "x"]:
        try:
            print(maybe(text))
        except Exception:
            print(fallback())
        print(pair(text, "1"), pair("0", text))
        try:
            try:
                print(read(text))
            except Exception:
                print(read("bad"))
        except Exception:
            print(9)
        try:
            print(first(text, "bad"))
        except Missing:
            print("both failed")
    try:
        print(save("out"))
    except Exception:
        print(len(read_text("out") or stop))
    try:
        remove_file("out")
    except Exception:
        pass
    try:
        remove_file("out")
    except Exception:
        pass
"""


def run(folder: Path, program: str) -> str:
    """Run a complete program in its own folder."""
    path = folder / "shop.crn"
    path.write_text(program, encoding="utf-8")
    ran = carnelian("run", path.name, folder=folder)
    assert ran.returncode == 0, ran.stderr
    return ran.stdout


def test_same_as_try(tmp_path: Path):
    """Check call order, skipped arms, repeated failures and flushing the file before recovery."""
    short = run(tmp_path, COMMON + SHORT)
    assert short == run(tmp_path, COMMON + LONG)
    assert short.startswith("read '0'\n0\n")
    assert short.endswith("read 'bad'\n5\n")
    assert not (tmp_path / "out").exists()


def test_value_positions(tmp_path: Path):
    """Each expression consumes its own handler. A false result is still a result."""
    program = """def main():
    fallback = -1
    texts = ["0", "x", "1"]
    parsed = [int(t) fallback None for t in texts]
    print(parsed, [t for t in texts if int(t) fallback 0])
    port: (str) -> int = lambda t: int(t) fallback fallback
    print(port("x"), f"{int('bad') fallback 9}")
    print(int("x") if True else 1 fallback 2)
    print(int("x") fallback 2 if False else 3)
    print(int("0") or 5 fallback 6, int("0") fallback 5 or 6)
"""
    assert run(tmp_path, program) == "[0, None, 1] ['1']\n-1 9\n2\n3\n5 0\n"


def test_discarded_rust_errors(tmp_path: Path):
    """A recovery path need not name the Rust error or unify its type arguments."""
    program = """from rust.tokio.sync.broadcast import channel
from rust.url import Url


def main():
    words, _ = channel[str](1)
    numbers, _ = channel[int](1)
    words.send("one") fallback pass
    print(words.send("two") fallback 7)
    try:
        words.send("three")
        numbers.send(4)
    except Exception:
        print("closed")

    url = Url.parse("https://example.org/") or stop
    url.set_scheme("bad scheme") fallback pass
    try:
        url.set_scheme("another bad scheme")
    except Exception:
        print(url.scheme())
"""
    assert run(tmp_path, program) == "7\nclosed\nhttps\n"


def test_cleanup_before_an_ignored_error(tmp_path: Path):
    """A context manager sees the Rust error even if the final handler ignores it."""
    program = """from rust.url import Url


class Watch:
    def __enter__(self) -> Watch:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None):
        if error is not None:
            print(error)


def main():
    try:
        with Watch():
            _ = Url.parse("bad")
    except Exception:
        print("caught")
"""
    assert run(tmp_path, program) == "relative URL without a base\ncaught\n"


def test_nothing_is_a_result(tmp_path: Path):
    """Two sides without a value can stand where a function gives one back."""
    program = COMMON + """

def save_late(text: str) raise Missing:
    print(read(text) or raise)


def both(text: str):
    return save_late(text) fallback None


def main():
    late = lambda: save_late("") fallback save_late("") fallback None
    late()
    both("")
    both("5")
    save_late("") fallback None
    save_late("") fallback pass
"""
    lost = "read ''\n"
    assert run(tmp_path, program) == lost * 3 + "read '5'\n5\n" + lost * 2


def test_await(tmp_path: Path):
    """Only a failed await should start the other operation."""
    program = """async def number(t: str) -> int raise Missing:
    print(t)
    return int(t) or raise Missing("bad")


class Missing(Exception):
    pass


async def main():
    for t in ["0", "bad"]:
        print(await number(t) fallback await number("7") or stop)
"""
    assert run(tmp_path, program) == "0\n0\nbad\n7\n7\n"


@pytest.mark.parametrize(
    "left",
    ['(int("bad") or stop)', "xs[1]", "xs[0] + 9223372036854775807"],
)
def test_stops(tmp_path: Path, left: str):
    """A stop bypasses the handler even when another part of the expression may fail."""
    program = f"""def main():
    xs = [1]
    print({left} + int("0") fallback 9)
"""
    (tmp_path / "stop.crn").write_text(program, encoding="utf-8")
    ran = carnelian("run", "stop.crn", folder=tmp_path)
    assert ran.returncode != 0 and not ran.stdout and "stop.crn:3" in ran.stderr, ran.stderr


@pytest.mark.parametrize(
    ("expression", "hint"),
    [
        ("5 fallback 8", "remove `fallback`"),
        ("x fallback 5", "x if x is not None else 5"),
        ("int(t) or stop fallback 8", "remove `fallback`"),
        ("int(t) or raise fallback 8", "remove `fallback`"),
        ("int(t) fallback pass", "`pass` is not a value"),
        ("int(t) or 5", "int(t) fallback 5"),
        ("int(t) or 5", "(int(t) or raise) or 5"),
        ('int(t) fallback "bad"', "int and str"),
        ("int(t) fallback int(t)", "nothing says what happens"),
    ],
)
def test_errors(tmp_path: Path, expression: str, hint: str):
    """Only an unhandled failure can feed a fallback with a compatible result."""
    source = f"def check(t: str, x: int | None):\n    print({expression})\n"
    (tmp_path / "bad.crn").write_text(source, encoding="utf-8")
    wrong = carnelian("check", "bad.crn", folder=tmp_path)
    assert wrong.returncode == 1 and hint in wrong.stderr, wrong.stderr
