"""An open error declaration and the concrete failures that pass through it."""

from pathlib import Path

import pytest
from crates import to_rust
from test_crate_checks import check
from test_run import run

PAIR = """class Odd(ValueError):
    n: int
    half: int


class Low(Exception):
    n: int
    limit: int


def test_number(n: int) raise Odd, Low:
    if n < 0:
        raise Low(n, 0)
    if n % 2:
        raise Odd(n, n // 2)
"""


def test_same_header(tmp_path: Path):
    """A bare clause means exactly the root, with one pointer even with several possible errors."""
    source = PAIR + """

def half(n: int) -> int raise:
    test_number(n) or raise
    return n // 2


def main():
    for n in [-1, 3, 4]:
        try:
            print(half(n))
        except Odd as e:
            print(e.half)
        except Exception as e:
            if isinstance(e, Low):
                print(e.n)
    check_error()


def check_error():
    rust:
        let n: Result<i64, crn::Exception> = half(1);
        assert!(n.unwrap_err().is::<Odd>());
        assert_eq!(std::mem::size_of::<crn::Exception>(), std::mem::size_of::<usize>());
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "-1\n1\n2\n"
    path = tmp_path / "main.crn"
    bare = to_rust(path)
    path.write_text(source.replace("int raise:", "int raise Exception:"), encoding="utf8")
    assert bare == to_rust(path)


@pytest.mark.parametrize("caught", ["(Odd, Low)", "Exception"])
def test_common_fields_and_rethrow(tmp_path: Path, caught: str):
    """The incoming type set admits only common fields until the error is narrowed."""
    source = PAIR + f"""

def relay(n: int) raise Odd, Low:
    try:
        test_number(n)
    except {caught} as e:
        print(e.n, e, str(e), f"{{e}}")
        if isinstance(e, Odd):
            print(e.half)
        raise e


def main():
    for n in [-1, 3]:
        try:
            relay(n)
        except Exception as problem:
            match problem:
                case Odd() as odd:
                    print(odd.n)
                case Low() as low:
                    print(low.limit)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    low, odd = "Low(n=-1, limit=0)", "Odd(n=3, half=1)"
    assert out == f"-1 {low} {low} {low}\n0\n3 {odd} {odd} {odd}\n1\n3\n"
    path = tmp_path / "main.crn"
    path.write_text(source.replace("print(e.n,", "print(e.half,"), encoding="utf8")
    result = check(tmp_path, path.name)
    assert result.returncode == 1 and "half" in result.stderr


def test_change_and_raise_the_actual_error(tmp_path: Path):
    """A change through the narrowed name reaches the caller without adding a cause."""
    source = PAIR + """

def open_error(n: int) raise:
    test_number(n) or raise


def relay(n: int) raise:
    try:
        open_error(n)
    except Exception as problem:
        if isinstance(problem, Odd):
            problem.n = 9
            raise problem
        raise


def main():
    rust:
        let odd = relay(3).unwrap_err();
        assert_eq!(odd.downcast_ref::<Odd>().unwrap().n, 9);
        assert!(std::error::Error::source(&odd).is_none());
        assert_eq!(relay(-1).unwrap_err().downcast_ref::<Low>().unwrap().n, -1);
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong and not out, wrong


def test_parent_and_unbound_rethrow(tmp_path: Path):
    """A parent catches its subclass; a bare rethrow keeps which member arrived."""
    source = PAIR + """

class Below(Low):
    offset: int


def fail() raise Low:
    raise Below(-1, 0, 6)


def again(n: int) raise Odd, Low:
    try:
        test_number(n)
    except (Odd, Low):
        raise


def main():
    try:
        fail()
    except Low as e:
        if isinstance(e, Below):
            print(e.offset)
    try:
        again(3)
    except ValueError as value:
        print(value)
    except Low:
        print("too low")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "6\nOdd(n=3, half=1)\n"


def test_unused_error(tmp_path: Path):
    """A concrete function and handlers without bindings require no open error type."""
    source = PAIR + """

def main():
    try:
        test_number(3)
    except Exception:
        print("bad")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "bad\n"
    assert "crn::Exception" not in to_rust(tmp_path / "main.crn")


def test_cross_file_family(tmp_path: Path):
    """The parser error is a ValueError even if the conversion happens in another module."""
    (tmp_path / "numbers.crn").write_text(
        "def number(s: str) -> int raise:\n    return int(s) or raise\n", encoding="utf8"
    )
    source = """from .numbers import number


def main():
    try:
        print(number("?") + 1)
    except ValueError as e:
        if isinstance(e, ParseError):
            print(e.message == str(e))
    except Exception:
        print("other")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "True\n"


@pytest.mark.parametrize("name", ["ValueError", "TypeError", "IndexError", "RuntimeError"])
def test_builtin_family(tmp_path: Path, name: str):
    """A built-in error can be constructed, propagated and handled by name."""
    source = f"""def fail() raise {name}:
    raise {name}("too far")


def main():
    try:
        fail()
    except {name} as e:
        print(e.message, str(e))
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "too far too far\n"


def test_io_cause(tmp_path: Path):
    """The root can hold a cause without changing the payload from Rust."""
    source = """def load(path: str) -> str raise:
    try:
        return read_text(path)
    except IoError as io:
        raise io from ValueError("missing")


def main():
    rust:
        let e = load("no such file").unwrap_err();
        assert!(e.is::<std::io::Error>());
        println!("{}", std::error::Error::source(&e).unwrap());
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "missing\n"


def test_callback_and_storage(tmp_path: Path):
    """A function receiving a fallible callback accepts a specific failure or none at all."""
    source = """class Report:
    error: Exception


def first(s: str) -> int:
    return len(s)


def second(s: str) -> int raise ParseError:
    return int(s) or raise


def apply(f: (str) -> int raise) -> int raise:
    return f("tea") or raise


def show(e: Exception):
    print(e)


def main():
    print(apply(first) or stop)
    try:
        print(apply(second))
    except ParseError:
        print("bad number")
    except Exception:
        print("other")
    errors: list[Exception] = [Exception("one"), RuntimeError("two")]
    for e in errors:
        show(Report(e).error)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "3\nbad number\none\ntwo\n"


@pytest.mark.parametrize(
    ("body", "why"),
    [
        ("def f() raise ParseError:\n    fail() or raise", "Exception"),
        ("def f():\n    fail()", "nothing says what happens"),
        ("def f():\n    try:\n        fail()\n    except:\n        pass", "except"),
        (
            "def f(xs: list[int]):\n    try:\n        print(xs[9])\n"
            "    except IndexError:\n        pass",
            "nothing in this `try`",
        ),
    ],
)
def test_unknown_is_not_specific(tmp_path: Path, body: str, why: str):
    """The root does not imply a particular error, an implicit handler or a catchable stop."""
    source = 'def fail() raise:\n    raise Exception("x")\n\n\n' + body + "\n"
    (tmp_path / "main.crn").write_text(source, encoding="utf8")
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and why in result.stderr
