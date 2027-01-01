"""Open handlers keep the original failure until a concrete owner is required."""

from pathlib import Path

import pytest
from crates import LIBRARY
from test_crate_checks import PACKAGE, check
from test_run import run

LIB = """use std::fmt;

#[derive(Debug)]
pub struct Fault(pub i64);

impl fmt::Display for Fault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "fault {}", self.0)
    }
}

impl std::error::Error for Fault {}

#[derive(Debug)]
pub struct Inner(Fault);

impl fmt::Display for Inner {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("outer")
    }
}

impl std::error::Error for Inner {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

#[derive(Debug)]
pub struct Token(pub i64);

#[derive(Debug, Clone)]
pub struct Stamp(pub i64);

pub fn token() -> Token { Token(4) }
pub fn stamp() -> Stamp { Stamp(8) }
pub fn read_stamp(s: &Stamp) -> i64 { s.0 }
pub fn read_token(t: &Token) -> i64 { t.0 }

pub fn failed() -> Result<i64, Fault> {
    Err(Fault(7))
}

pub fn unreadable() -> Result<i64, std::io::Error> {
    Err(std::io::Error::new(std::io::ErrorKind::InvalidData, Inner(Fault(9))))
}
"""


@pytest.fixture
def native(tmp_path: Path) -> Path:
    """A crate with a non-Clone error and an I/O failure that has a source of its own."""
    (tmp_path / "src").mkdir()
    (tmp_path / "src/lib.rs").write_text("")
    lib = tmp_path / "faults"
    (lib / "src").mkdir(parents=True)
    (lib / "src/lib.rs").write_text(LIB)
    (lib / "Cargo.toml").write_text(PACKAGE.replace("shop", "faults"))
    req = (
        f'[dependencies]\nfaults = {{ path = "faults" }}\ncarnelian-std = {{ path = "{LIBRARY}" }}'
    )
    (tmp_path / "Cargo.toml").write_text(PACKAGE + req, encoding="utf8")
    return tmp_path


NATIVE = """from rust.faults import Fault, failed, unreadable


def fail(mutable log: list[Exception], io: bool) raise:
    try:
        if io:
            _ = unreadable() or raise
        _ = failed() or raise
    except Exception as e:
        log.append(e)
        raise e
"""


def test_borrowed_error(native: Path):
    """Neither handler selection nor rethrow requires ownership of a foreign payload."""
    source = NATIVE + """

def relay(mutable log: list[Exception], io: bool) raise:
    try:
        fail(log, io)
    except Fault as b:
        print("fault", b)
        raise b
    except IoError as e:
        print("io", e)
        raise e
    except Exception:
        print("wrong class")


def main():
    rust:
        let log = crn::shared(Vec::<crn::Exception>::new());
        let fault = relay(&log, false).unwrap_err();
        let io = relay(&log, true).unwrap_err();
        let saved = log.borrow();
        assert!(std::ptr::eq(fault.error(), saved[0].error()));
        assert!(std::ptr::eq(io.error(), saved[1].error()));
        let native = io.downcast_ref::<std::io::Error>().unwrap();
        assert_eq!(native.kind(), std::io::ErrorKind::InvalidData);
        println!("{}", std::error::Error::source(native).unwrap());
"""
    code, out, wrong = run(native, source)
    assert code == 0 and not wrong, wrong
    assert out == "fault fault 7\nio outer\nfault 9\n"


@pytest.mark.parametrize("kind", ["IoError", "Fault", "Fault, IoError"])
def test_original_required(native: Path, kind: str):
    """A shared payload cannot be reconstructed to satisfy a concrete return signature."""
    catches = f"({kind})" if "," in kind else kind
    source = NATIVE + f"""

def relay(mutable log: list[Exception]) raise {kind}:
    try:
        fail(log, True)
    except {catches} as b:
        raise b
    except Exception:
        pass
"""
    (native / "main.crn").write_text(source)
    result = check(native, "main.crn")
    assert result.returncode == 1 and "needs the original error" in result.stderr
    assert "raise Exception" in result.stderr


@pytest.mark.parametrize("again", ["raise b", "raise"])
def test_rethrow_into_outer_handler(native: Path, again: str):
    """A concrete outer handler selects the borrowed payload without removing its carrier."""
    source = NATIVE + f"""

def main():
    log: list[Exception] = []
    try:
        try:
            fail(log, False)
        except Fault as b:
            {again}
        except Exception:
            raise
    except Fault as fault:
        print("outer", fault, log[0])
    except Exception:
        print("missed")
"""
    code, out, wrong = run(native, source)
    assert code == 0 and not wrong, wrong
    assert out == "outer fault 7 fault 7\n"


@pytest.mark.parametrize("statement", ["return b", "opt: Fault | None = b\n        return opt"])
def test_optional_owner(native: Path, statement: str):
    """An optional value has to own its contents, even before it leaves the function."""
    source = NATIVE + f"""

def get(mutable log: list[Exception]) -> Fault | None:
    try:
        fail(log, False)
    except Fault as b:
        {statement}
    except Exception:
        pass
    return None
"""
    (native / "main.crn").write_text(source)
    result = check(native, "main.crn")
    assert result.returncode == 1 and "needs the original error" in result.stderr


@pytest.mark.parametrize("statement", ["return b", "opt: Fault | None = b\n        return opt"])
def test_optional_concrete_error(native: Path, statement: str):
    """A native exception name is a borrow even with no open handler around it."""
    source = f"""from rust.faults import Fault, failed


def grab() -> Fault | None:
    try:
        _ = failed() or raise
    except Fault as b:
        {statement}
    return None
"""
    (native / "main.crn").write_text(source)
    result = check(native, "main.crn")
    assert result.returncode == 1 and "cannot be copied" in result.stderr, result.stderr


@pytest.mark.parametrize("given", ["t", "alias"])
def test_optional_borrowed_struct(native: Path, given: str):
    """Aliasing a native parameter cannot turn a borrowed value into an owned one."""
    source = f"""from rust.faults import Token


def grab(t: Token) -> Token | None:
    alias = t
    return {given}
"""
    (native / "main.crn").write_text(source)
    result = check(native, "main.crn")
    assert result.returncode == 1 and "cannot be copied" in result.stderr, result.stderr


def test_optional_transfer_and_copy(native: Path):
    """Fresh values move, while a borrowed cloneable value can be copied."""
    source = """from rust.faults import Token, Stamp, token, stamp, read_token, read_stamp


def fresh() -> Token | None:
    return token()


def keep(s: Stamp) -> Stamp | None:
    return s


def main():
    t = fresh()
    s = stamp()
    saved = keep(s)
    if t is not None and saved is not None:
        print(read_token(t), read_stamp(s), read_stamp(saved))
"""
    code, out, wrong = run(native, source)
    assert code == 0 and not wrong, wrong
    assert out == "4 8 8\n"


def test_parent_field_after_conversion(tmp_path: Path):
    """Writing a field through the parent still updates the actual subclass."""
    source = """class Base(Exception):
    code: int


class Sub(Base):
    detail: str


def fail() raise:
    e: Exception = Sub(7, "hi")
    raise e


def change() raise:
    try:
        fail()
    except Exception as e:
        if isinstance(e, Base):
            e.code = 99
            raise e
        raise


def main():
    try:
        change()
    except Sub as e:
        print(e.code, e.detail)
    except Exception:
        print("wrong")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "99 hi\n"


def test_cause_on_imported_concrete_payload(tmp_path: Path):
    """The original declaration supplies storage for a cause set in another file."""
    (tmp_path / "errors.crn").write_text("class Bad(Exception):\n    code: int\n")
    (tmp_path / "source.crn").write_text("""from .errors import Bad


def fail() raise:
    e: Exception = Bad(7)
    raise e from RuntimeError("reason")
""")
    source = """from .errors import Bad
from .source import fail


def show(b: Bad):
    rust:
        println!("{}", std::error::Error::source(&b).unwrap());


def main():
    try:
        fail()
    except Bad as b:
        show(b)
    except Exception:
        print("wrong")
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong, wrong
    assert out == "reason\n"


@pytest.mark.parametrize("base", ["ValueError", "RuntimeError", "IndexError", "TypeError"])
def test_update_and_relay_in_family(tmp_path: Path, base: str):
    """Updating an inherited field and calling a method preserve the subclass at a family exit."""
    source = f"""class Parent({base}):
    code: int

    def bump(mutable self):
        self.code += 2


class Child(Parent):
    detail: str


def fail() raise {base}:
    e: {base} = Child(7, "hi")
    raise e


def relay() raise {base}:
    try:
        fail()
    except Parent as b:
        b.code += 10
        b.bump()
        raise b from RuntimeError("new")
    except {base}:
        raise


def main():
    rust:
        let failure = relay().unwrap_err();
        let child = failure.downcast_ref::<Child>().unwrap();
        assert_eq!((child.code, child.detail.as_str()), (19, "hi"));
        assert_eq!(std::error::Error::source(&failure).unwrap().to_string(), "new");
"""
    code, out, wrong = run(tmp_path, source)
    assert code == 0 and not wrong and not out, wrong


def test_shared_update(tmp_path: Path):
    """An update must not change a private copy while a list keeps the original error."""
    source = """class Problem(Exception):
    code: int


def fail(mutable log: list[Exception]) raise:
    e: Exception = Problem(7)
    log.append(e)
    raise e


def main():
    log: list[Exception] = []
    try:
        fail(log)
    except Problem as b:
        b.code = 99
        print(b.code)
    except Exception:
        pass
"""
    code, out, wrong = run(tmp_path, source)
    assert code != 0 and not out and "still held elsewhere" in wrong, wrong
    direct = source.replace("    raise e", "    if isinstance(e, Problem):\n        e.code = 99")
    (tmp_path / "main.crn").write_text(direct)
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and "would not see the change" in result.stderr
