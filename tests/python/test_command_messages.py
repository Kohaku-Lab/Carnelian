"""Messages and repairs for first programs and missing Rust tools."""

from pathlib import Path

import pytest
from test_examples import carnelian


def test_without_cargo(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Only commands that need Cargo ask for it; writing a Rust file still works."""
    monkeypatch.setenv("PATH", str(tmp_path))
    monkeypatch.delenv("CARGO", raising=False)
    (tmp_path / "hello.crn").write_text("def main():\n    print(1)\n", encoding="utf-8")
    built = carnelian("build", "hello.crn", "-o", "hello.rs", folder=tmp_path)
    assert built.returncode == 0, built.stderr
    assert "fn main(" in (tmp_path / "hello.rs").read_text(encoding="utf-8")

    (tmp_path / "uses.crn").write_text("from rust.regex import Regex\n", encoding="utf-8")
    for args in [
        ("cargo", "--version"),
        ("cargo", "check"),
        ("run", "hello.crn"),
        ("wasm", "hello.crn"),
        ("build", "uses.crn", "-o", "uses.rs"),
    ]:
        result = carnelian(*args, folder=tmp_path)
        assert result.returncode != 0, args
        assert "cannot find `cargo`" in result.stderr, result.stderr
        assert "https://rustup.rs" in result.stderr
        assert "Traceback" not in result.stderr


def test_open_repair(tmp_path: Path):
    """The suggested with line can replace the original, including its chosen name."""
    file = tmp_path / "order.crn"
    program = "def read(path: str) raise IoError:\n    with open(path) as f:\n        pass\n"
    file.write_text(program, encoding="utf-8")
    wrong = carnelian("check", file.name, folder=tmp_path)
    assert wrong.returncode == 1
    suggestion = wrong.stderr.split("pass it on to the caller:")[1].splitlines()[0].strip()
    assert suggestion == "with (open(path) or raise) as f:"

    file.write_text(program.replace("with open(path) as f:", suggestion), encoding="utf-8")
    fixed = carnelian("check", file.name, folder=tmp_path)
    assert fixed.returncode == 0, fixed.stderr


def test_more_than_one_resource(tmp_path: Path):
    """A partial repair leaves the other resource on the line."""
    file = tmp_path / "pair.crn"
    program = (
        "def read(path: str) raise IoError:\n"
        "    with (open(path) or raise) as first, open(path) as second:\n        pass\n"
    )
    file.write_text(program, encoding="utf-8")
    wrong = carnelian("check", file.name, folder=tmp_path)
    assert wrong.returncode == 1
    suggestion = wrong.stderr.split("pass it on to the caller:")[1].splitlines()[0].strip()
    assert suggestion == "(open(path) or raise)"
    file.write_text(program.replace("open(path) as second", f"{suggestion} as second"), "utf-8")
    fixed = carnelian("check", file.name, folder=tmp_path)
    assert fixed.returncode == 0, fixed.stderr


def test_no_return_type(tmp_path: Path):
    """The arrow and None go away together, leaving the colon and any errors in place."""
    file = tmp_path / "empty.crn"
    program = "def main() -> None:\n    pass\n"
    file.write_text(program, encoding="utf-8")
    wrong = carnelian("check", file.name, folder=tmp_path)
    assert wrong.returncode == 1
    assert "remove `-> None`" in wrong.stderr
    assert "int | None" not in wrong.stderr

    file.write_text(program.replace(" -> None", ""), encoding="utf-8")
    fixed = carnelian("check", file.name, folder=tmp_path)
    assert fixed.returncode == 0, fixed.stderr
