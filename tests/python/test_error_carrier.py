"""Concrete errors passing through a handler or function without a fixed error type."""

from pathlib import Path

from test_examples import carnelian
from test_run import run

ERRORS = """class Bad(ValueError):
    code: int


class Small(Bad):
    note: str


class Other(Exception):
    code: int
"""


def test_subclasses_and_shared_values(tmp_path: Path):
    """Sharing an error keeps both its own class and each ancestor visible to every test."""
    source = ERRORS + """

def fail(mutable log: list[Exception]) raise:
    e: Exception = Small(7, "seven")
    log.append(e)
    raise e


def main():
    log: list[Exception] = []
    try:
        fail(log)
    except Bad as bad:
        print(bad.code)
    except Exception:
        print("wrong class")
    try:
        fail(log)
    except ValueError as error:
        print(isinstance(error, Small), isinstance(error, Bad))
        if isinstance(error, Bad):
            print(error.code)
    except Exception:
        print("wrong family")
    for item in log:
        match item:
            case Bad() as b:
                print(b.code)
            case _:
                print("wrong pattern")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "7\nTrue True\n7\n7\n7\n"


def test_replacement_cause_on_concrete_catch(tmp_path: Path):
    """A concrete catch must not revive an old cause or discard a replacement."""
    source = ERRORS + """

def fail() raise:
    raise Bad(1) from Other(0)


def replace(clear: bool) raise:
    try:
        fail()
    except Exception as e:
        if clear:
            raise e from None
        raise e from Other(2)


def cause(e: Bad):
    rust:
        println!("{:?}", std::error::Error::source(&e).map(|one| one.to_string()));


def main():
    for clear in [True, False]:
        try:
            replace(clear)
        except Bad as e:
            cause(e)
        except Exception:
            print("wrong")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == 'None\nSome("Other(code=2)")\n'


def test_narrowed_io(tmp_path: Path):
    """Read the non-copyable payload by reference, then hand it to a concrete caller."""
    source = ERRORS + """

def load(n: int) raise IoError, Bad:
    if n == 0:
        _ = read_text("missing") or raise
    raise Bad(n)


def relay(n: int) raise IoError, Bad:
    try:
        load(n)
    except (IoError, Bad) as e:
        if isinstance(e, Bad):
            print(e.code)
            raise e
        print(len(str(e)) > 0)
        raise e


def main():
    for n in [0, 1]:
        try:
            relay(n)
        except IoError:
            print("io")
        except Bad:
            print("bad")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "True\nio\n1\nbad\n"


def test_all_rethrown_errors(tmp_path: Path):
    """The bare rethrow has every outgoing error, not just the first one."""
    source = ERRORS + """

def fail(n: int) raise Bad, Other:
    if n == 0:
        raise Small(7, "seven")
    raise Other(3)


def relay(n: int) raise:
    try:
        fail(n)
    except (Bad, Other) as e:
        print(e.code)
        raise


def main():
    for n in [0, 1]:
        relay(n) fallback pass
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "7\n3\n"
    result = carnelian("explain", "main.crn", folder=tmp_path)
    assert result.returncode == 0 and "relay may raise Bad, Other" in result.stdout


def test_open_cleanup(tmp_path: Path):
    """Closing a producer or a context manager can raise a family and retain the earlier error."""
    source = ERRORS + """

class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise:
        raise ValueError("closing")


def leave() raise:
    with Gate():
        raise RuntimeError("body")


def check_history():
    rust:
        let error = leave().unwrap_err();
        let before: Vec<_> = error.contexts().map(|one| one.to_string()).collect();
        println!("{}: {}", error, before.join(","));


def numbers() -> yield int raise:
    yield 1
    raise Bad(2)


def main():
    check_history()
    try:
        for n in numbers():
            print(n)
    except Bad as e:
        print(e.code)
    except Exception:
        print("wrong")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "closing: body\n1\n2\n"
