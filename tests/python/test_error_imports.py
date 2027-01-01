"""The error name Rust callers see and the helper names that stay inside the module."""

import subprocess
from pathlib import Path

import pytest
from crates import build, build_extension, to_rust
from test_crate_checks import check
from test_run import run

PARSE = """def read(text: str) -> int raise ParseError:
    return int(text) or raise
"""
EXPORT = "pub use crn::ParseError;"


def generated(folder: Path, source: str) -> str:
    """Compile one module and return its Rust source."""
    path = folder / "main.crn"
    path.write_text(source, encoding="utf8")
    return to_rust(path)


def test_private_result(tmp_path: Path, monkeypatch):
    """A private parser has no public import even when another function uses it."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    source = PARSE.replace("read(", "_read(") + """

def main():
    try:
        print(_read("bad"))
    except ParseError:
        print("caught")
"""
    rust = generated(tmp_path, source)
    assert EXPORT not in rust and "Result<i64, crn::ParseError>" in rust
    assert run(tmp_path, source) == (0, "caught\n", "")


def test_include_public_name(tmp_path: Path):
    """A Rust client can name the type of the result even in an included private module."""
    source = PARSE + """

def _inner(text: str) -> int raise ParseError:
    return read(text) or raise


def use_reader(reader: (str) -> int raise ParseError) -> int:
    return reader("7") or stop


def probe():
    rust:
        use std::num::ParseIntError as ParseError;
        let _: ParseError = "bad".parse::<i32>().unwrap_err();
        let _: crn::ParseError = read("bad").unwrap_err();
"""
    rust = generated(tmp_path, source)
    assert rust.count(EXPORT) == 1
    assert rust.count("Result<i64, ParseError>") >= 3
    assert "let _: crn::ParseError" in rust
    path = tmp_path / "parser.rs"
    path.write_text(rust, encoding="utf8")
    main = f"""mod parser {{ include!("{path.as_posix()}"); }}
fn main() {{
    let error: parser::ParseError = parser::read("bad").unwrap_err();
    assert!(!error.message.is_empty());
    let read: std::rc::Rc<dyn Fn(&str) -> Result<i64, parser::ParseError>> =
        std::rc::Rc::new(parser::read);
    assert_eq!(parser::use_reader(&read), 7);
    parser::probe();
}}
"""
    binary = build("error-import", {"consumer": main})["consumer"]
    subprocess.run([binary], check=True)


def test_cross_module_error(tmp_path: Path, monkeypatch):
    """An imported parser, a local conversion, and a custom error have distinct names."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    (tmp_path / "parser.crn").write_text(PARSE, encoding="utf8")
    source = """from .parser import read


class Missing(Exception):
    pass


def relay(text: str) -> int raise Missing, ParseError:
    if not text:
        raise Missing("empty")
    return read(text) or raise


def main():
    for text in ["8", "bad", ""]:
        try:
            print(relay(text))
        except ParseError:
            print("invalid")
        except Missing as problem:
            print(problem)
"""
    rust = generated(tmp_path, source)
    assert EXPORT in rust and "ParseError(ParseError)" in rust
    assert "super::parser::ParseError" in rust
    assert run(tmp_path, source) == (0, "8\ninvalid\nempty\n", "")


def test_python_error(tmp_path: Path):
    """A Python export still maps a parse failure to ValueError."""
    rust = generated(tmp_path, "export read to python\n\n" + PARSE)
    module = build_extension("imported_failure", rust)
    assert module.read("7") == 7
    with pytest.raises(ValueError):
        module.read("bad")


@pytest.mark.parametrize(
    "declaration",
    [
        "class ParseError(Exception):\n    pass",
        "from .other import Fault as ParseError",
        "from rust.std.num import ParseIntError as ParseError",
    ],
)
def test_reserved_error_name(tmp_path: Path, declaration: str):
    """An explicit declaration or import cannot shadow the built-in type."""
    (tmp_path / "other.crn").write_text("class Fault(Exception):\n    pass\n")
    (tmp_path / "main.crn").write_text(declaration + "\n\n" + PARSE)
    result = check(tmp_path, "main.crn")
    assert result.returncode == 1 and "`ParseError` is a type of the language" in result.stderr


def test_only_real_family_paths(tmp_path: Path, monkeypatch):
    """Messages and Rust comments mentioning helper paths do not import those helpers."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    source = """def main():
    rust:
        /* crn::Exception /* crn::TypeError */ */
        // crn::RuntimeError
        println!("{}", r#"crn::IndexError crn::ValueError"#);
"""
    rust = generated(tmp_path, source)
    assert "pub use carnelian_std::" not in rust
    assert run(tmp_path, source) == (0, "crn::IndexError crn::ValueError\n", "")


@pytest.mark.parametrize(
    "kind", ["Exception", "ValueError", "TypeError", "IndexError", "RuntimeError"]
)
def test_named_family(tmp_path: Path, monkeypatch, kind: str):
    """A family in a signature needs its own helper, even when its handler has no name."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    source = f"""def fail() raise {kind}:
    raise {kind}("sample")


def main():
    try:
        fail()
    except {kind}:
        print("caught")
"""
    rust = generated(tmp_path, source)
    assert f"pub use carnelian_std::{kind};" in rust
    assert run(tmp_path, source) == (0, "caught\n", "")
