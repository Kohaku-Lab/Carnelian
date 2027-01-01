"""Messages and repairs for first programs and missing Rust tools."""

import re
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


@pytest.mark.parametrize(
    ("source", "message"),
    [
        ("rust.no_such_shop_crate", "could not check the crate `no_such_shop_crate`"),
        ("rust.std.fs", "has no `Missing`"),
        ("rust.regex", "cannot find `cargo`"),
        (".absent", "there is no absent.crn"),
    ],
)
def test_failed_import(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, source: str, message: str):
    """One diagnostic at the import, even when the name appears in several expressions."""
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    if source == "rust.regex":
        monkeypatch.setenv("PATH", str(tmp_path))
        monkeypatch.delenv("CARGO", raising=False)

    path = tmp_path / "orders.crn"
    program = f"""from {source} import Missing as Item


def read(x: Item):
    print((Item("x") or stop).matches("x"))
    print(Item.new(1), x.name)
    make = Item
    print(make(1))
    print([Item(1), Item(2)])
"""
    for extra in ["", "    print(unrelated)\n"]:
        path.write_text(program + extra, encoding="utf-8")
        result = carnelian("check", path.name, folder=tmp_path)
        assert result.returncode == 1, result.stderr
        diagnostics = re.findall(r"^orders\.crn:\d+:\d+: .*", result.stderr, re.M)
        assert len(diagnostics) == (2 if extra else 1), result.stderr
        assert message in diagnostics[0], result.stderr
        if extra:
            assert "there is no `unrelated`" in diagnostics[1], result.stderr


def test_partial_import(tmp_path: Path):
    """Other names on the same import line still have their declared signatures."""
    tools = "def total(count: int) -> int:\n    return count * 10\n"
    (tmp_path / "tools.crn").write_text(tools, encoding="utf-8")
    program = """from .tools import Missing as Item, total


def read():
    print(Item())
    print(total("bad"))
"""
    (tmp_path / "main.crn").write_text(program, encoding="utf-8")
    result = carnelian("check", "main.crn", folder=tmp_path)
    assert result.returncode == 1, result.stderr
    errors = re.findall(r"^main\.crn:\d+:\d+: .*", result.stderr, re.M)
    assert len(errors) == 2, result.stderr
    assert "`tools` has no `Missing`" in errors[0]
    assert "`count` is int, and this is str" in errors[1]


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
    """Both spellings of a function returning nothing reject a value in return."""
    file = tmp_path / "empty.crn"
    program = "def main() -> None:\n    pass\n"
    for text in (program, program.replace(" -> None", "")):
        file.write_text(text, encoding="utf-8")
        fixed = carnelian("check", file.name, folder=tmp_path)
        assert fixed.returncode == 0, fixed.stderr
        file.write_text(text.replace("pass", "return 3"), encoding="utf-8")
        wrong = carnelian("check", file.name, folder=tmp_path)
        assert wrong.returncode == 1 and "return 3" in wrong.stderr
