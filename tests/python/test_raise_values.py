"""Errors and their causes are values, not just constructors or names in a handler."""

from pathlib import Path

import pytest
from crates import to_rust
from test_crate_checks import check
from test_run import run

ERRORS = """class Bad(Exception):
    n: int


class Small(Bad):
    pass


class Box:
    error: Bad


def new(n: int) -> Bad:
    print("made", n)
    return Bad(n)
"""


def test_error_expressions(tmp_path: Path):
    """The raised value is evaluated before the cause, and before any cleanup."""
    source = ERRORS + """

def fail(box: Box) raise Bad:
    try:
        raise box.error from new(1)
    except Bad as e:
        e.n += 1
        other = e
        try:
            raise other
        finally:
            other.n += 10
            print("after", other.n)


def main():
    try:
        fail(Box(Small(3)))
    except Small as e:
        print("small", e.n)
    except Bad:
        print("wrong type")
    try:
        raise new(5) from new(4)
    except Bad as e:
        print("top", e.n)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["made 1", "after 14", "small 4", "made 5", "made 4", "top 5"]


def test_lazy_replacement_error(tmp_path: Path):
    """A fallible argument of a replacement runs exactly once, and only on failure."""
    source = """class ConfigError(Exception):
    pass


def load(path: str) -> str raise ParseError:
    print("load", path)
    if path == "bad":
        return str(int(path) or raise)
    return path


def read(path: str) -> str raise ConfigError:
    return load(path) or raise ConfigError(load("b") or stop)


def main():
    print(read("ok") or stop)
    try:
        print(read("bad"))
    except ConfigError as e:
        print("caught", e)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["load ok", "ok", "load bad", "load b", "caught b"]


def test_saved_error_is_only_consumed_on_failure(tmp_path: Path):
    """Success leaves a named replacement available, including on the next iteration."""
    source = ERRORS + """

def one(s: str) -> int raise Bad:
    saved = Bad(7)
    x = int(s) or raise saved
    print("after", saved.n)
    return x


def many(xs: list[str]) -> list[int] raise Bad:
    saved = Bad(8)
    out: list[int] = []
    for s in xs:
        out.append(int(s) or raise saved)
    return out


def main():
    print(one("5") or stop)
    print(many(["1", "2"]) or stop)
    try:
        print(one("bad"))
    except Bad as e:
        print(e.n)
    try:
        print(many(["3", "bad"]))
    except Bad as e:
        print(e.n)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["after 7", "5", "[1, 2]", "7", "8"]


def test_cause_evaluation_like_arguments(tmp_path: Path):
    """The second argument can change a field of the first before the call or raise."""
    source = ERRORS + """

def change(mutable e: Bad) -> Bad:
    e.n = 9
    return Bad(4)


def pair(left: Bad, right: Bad):
    print(left.n, right.n)


def main():
    a = Bad(2)
    pair(a, change(a))
    b = Bad(2)
    try:
        raise b from change(b)
    except Bad as e:
        print(e.n)
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["9 4", "9"]


def test_clear_without_storage(tmp_path: Path):
    """Clearing alone never adds a cause field to an error."""
    source = """class Bad(Exception):
    n: int


def again(e: Bad) raise Bad:
    raise e from None
"""
    path = tmp_path / "main.crn"
    path.write_text(source, encoding="utf8")
    made = to_rust(path)
    assert "struct Bad" in made and "cause: Option<" not in made


def test_chain_of_actual_subclass(tmp_path: Path):
    """Supplying the same error as the cause adds one finite link; None clears all links."""
    source = ERRORS + """

def first() raise Bad:
    raise Small(2) from Bad(1)


def relay(mode: int) raise Bad:
    try:
        first()
    except Bad as e:
        if mode == 0:
            raise e from e
        if mode == 1:
            raise e from Bad(3)
        if mode == 2:
            raise e from None
        if mode == 3:
            raise e
        if mode == 4:
            other = e
            again = other
            raise again
        if mode == 5:
            named = e
            raise named from named
        raise


def main():
    rust:
        for mode in 0..7 {
            let error = relay(mode).unwrap_err();
            let mut at: Option<&dyn std::error::Error> = Some(&error);
            let mut chain = Vec::new();
            while let Some(one) = at {
                assert!(chain.len() < 4);
                chain.push(one.to_string());
                at = one.source();
            }
            println!("{}", chain.join("/"));
        }
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == [
        "Small(n=2)/Small(n=2)/Bad(n=1)",
        "Small(n=2)/Bad(n=3)",
        "Small(n=2)",
        "Small(n=2)/Bad(n=1)",
        "Small(n=2)/Bad(n=1)",
        "Small(n=2)/Small(n=2)/Bad(n=1)",
        "Small(n=2)/Bad(n=1)",
    ]


IO = """def again(path: str) -> str raise IoError:
    try:
        return read_text(path)
    except IoError as problem:
        raise problem
"""


def test_rust_error_as_value(tmp_path: Path):
    """Raising and wrapping a non-Clone Rust error keeps the actual error, not just its text."""
    source = ERRORS + "\n\n" + IO + """

def wrap(path: str) -> str raise Bad:
    try:
        return again(path)
    except IoError as io:
        raise Bad(8) from io


def main():
    rust:
        let error = wrap("not_a_real_file").unwrap_err();
        let cause = std::error::Error::source(&error).unwrap();
        let io = cause.downcast_ref::<std::io::Error>().unwrap();
        println!("{:?}", io.kind());
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out.splitlines() == ["NotFound"]


@pytest.mark.parametrize("reason", ["problem", "None", "Bad(1)"])
def test_rust_error_cannot_store_a_cause(tmp_path: Path, reason: str):
    """A Rust error has no field for an explicitly supplied cause."""
    source = ERRORS + "\n\n" + IO.replace("raise problem", f"raise problem from {reason}")
    (tmp_path / "main.crn").write_text(source, encoding="utf8")
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and "`IoError` comes from Rust" in result.stderr
    assert "omit `from`" in result.stderr and 'raise Mine("…") from problem' in result.stderr


@pytest.mark.parametrize(
    ("statement", "why"),
    [
        ("raise None", "`raise` needs an error"),
        ("raise 1", "`raise` needs an error"),
        ("raise Bad(2) from 1", "`from` needs an error"),
        ("raise", "stands in no `except`"),
    ],
)
def test_missing_and_wrong_errors(tmp_path: Path, statement: str, why: str):
    """Only an absent expression stands for the caught error."""
    source = ERRORS + f"\n\ndef relay() raise Bad:\n    {statement}\n"
    (tmp_path / "main.crn").write_text(source, encoding="utf8")
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and why in result.stderr, result.stderr
