"""Typed key queries, text methods, slice-backed readers and optional removal."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import LIBRARY, cargo_build, to_rust
from test_crate_checks import check
from test_crate_workers import refused

MANIFEST = """[package]
name = "crate-queries"
version = "0.0.0"
edition = "2021"

[workspace]

[dependencies]
csv = "=1.4.0"
hashbrown = "=0.17.2"
indexmap = "=2.15.0"
quick-xml = "=0.42.0"
unicode-normalization = "=0.1.24"
unicode-segmentation = "=1.14.0"
unicode-width = "=0.2.3"
"""


@pytest.fixture
def project(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """Share pinned packages across independent examples built offline."""
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}", encoding="utf-8")
    runtime = f'\n[dependencies.carnelian-std]\npath = "{LIBRARY}"\nfeatures = ["own"]\n'
    (tmp_path / "Cargo.toml").write_text(MANIFEST + runtime, encoding="utf-8")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=tmp_path, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return tmp_path


def execute(project: Path, source: str) -> list[str]:
    """Run a complete program and check both streams."""
    main = project / "main.crn"
    main.write_text(source, encoding="utf-8")
    (project / "src/main.rs").write_text(to_rust(main), encoding="utf-8")
    target = cargo_build(project, "--offline")
    name = "crate-queries.exe" if os.name == "nt" else "crate-queries"
    ran = subprocess.run([target / name], cwd=project, capture_output=True, timeout=10)
    assert ran.returncode == 0 and not ran.stderr, ran.stderr
    return ran.stdout.decode("utf-8").splitlines()


def test_text_extensions(project: Path):
    """Only explicitly imported traits contribute methods, including renamed imports."""
    code = """from rust.unicode_normalization import UnicodeNormalization as Canonical
from rust.unicode_segmentation import UnicodeSegmentation
from rust.unicode_width import UnicodeWidthStr


def main():
    text: str = "Café".nfc().collect()
    print(text, text.width())
    for part in (text + "👩‍💻").graphemes(True):
        print(part, part.width())
"""
    assert execute(project, code) == ["Café 4", "C 1", "a 1", "f 1", "é 1", "👩‍💻 2"]
    missing = code.replace("from rust.unicode_width import UnicodeWidthStr", "")
    refused(project, missing, "str has no `width`")


def test_query_key(project: Path):
    """A missing key leaves the registration order intact; a wrong key type is rejected."""
    code = """from rust.indexmap import IndexSet


def main():
    names: IndexSet[str] = IndexSet()
    for name in ["a", "b", "c"]:
        names.insert(name)
    print(names.contains("a"), names.shift_remove("a"), names.shift_remove("a"))
    for name in names.iter():
        print(name)
"""
    assert execute(project, code) == ["True True False", "b", "c"]
    refused(project, code.replace('contains("a")', "contains(17)"), "str")


def test_reader_keeps_the_text(project: Path):
    """The first event borrows the XML rather than the next mutable read."""
    code = """from rust.quick_xml import Reader
from rust.quick_xml.events import Event


def main():
    xml = "<first/><second/>"
    reader = Reader.from_str(xml)
    first = reader.read_event() or stop
    second = reader.read_event() or stop
    match first:
        case Event.Empty(tag):
            print(tag.name()[0])
        case _:
            print("unexpected first event")
    match second:
        case Event.Empty(tag):
            print(tag.name()[0])
        case _:
            print("unexpected second event")
"""
    assert execute(project, code) == ["first", "second"]
    refused(project, code.replace("from_str(xml)", "from_str(2)"), "str")


@pytest.mark.parametrize("name", ["HashMap", "BTreeMap"])
def test_rust_map_optional_values(project: Path, name: str):
    """Only calls that distinguish a missing value from a present None need a nonoptional value."""
    prefix = f"""from rust.std.collections import {name}


def main():
    items: {name}[str, int | None] = {name}()
"""
    for method, line in [
        ("insert", 'items.insert("b", None)'),
        ("insert", 'items.insert("b", 4)'),
        ("get", 'print(items.get("b") is None)'),
        ("remove", 'print(items.remove("c") is None)'),
    ]:
        (project / "main.crn").write_text(prefix + f"    {line}\n", encoding="utf-8")
        result = check(project, "main.crn")
        assert result.returncode == 1, result.stderr
        assert f"`{method}` already uses None for a missing `V`" in result.stderr
        assert "use a type without None for `V`: int" in result.stderr
        assert "this is a bug in Carnelian" not in result.stderr

    assert execute(project, prefix + '    print(items.contains_key("b"), items.len())\n') == [
        "False 0"
    ]
    program = prefix.replace("int | None", "int") + """    items.insert("b", 4)
    print(items.get("b"), items.get("c"))
"""
    assert execute(project, program) == ["4 None"]


def test_optional_removal(project: Path):
    """An absent entry differs from a false value and removal preserves identity."""
    code = """class Player:
    score: int


def fallback() -> int raise IoError:
    print("fallback")
    return len(read_text("missing") or raise)


def main():
    player = Player(7)
    roster = {"a": player}
    row = roster.pop("a", None)
    if row is not None:
        row.score += 1
    print(player.score, len(roster))
    values: dict[str, int | None] = {"b": None}
    print(values.pop("b", None), "b" in values)
    votes = {"c": 0}
    votes.pop("d", None)
    try:
        print(votes.pop("c", fallback()))
    except IoError:
        print("c" in votes)
    print(votes.pop("c", None), votes.pop("c", None))
    team: dict[str, own Player] = {"z": Player(6)}
    removed = team.pop("z", None)
    if removed is not None:
        print(removed.score, len(team))
"""
    assert execute(project, code) == ["8 0", "None False", "fallback", "True", "0 None", "6 0"]
    refused(project, code.replace('pop("d", None)', 'pop("d", "wrong")'), "int")


def test_loop_header(project: Path):
    """A misplaced per-item handler explains the complete header and assignment repair."""
    code = """from rust.std.fs import File
from rust.std.io import BufRead, BufReader


def main():
    reader = BufReader(File.open("values.txt") or stop)
    for result in reader.lines():
        line = result or stop
        print(line)
"""
    header = "for line in reader.lines() or stop:"
    refused(project, code, header)
    corrected = code.replace("for result in reader.lines():\n        line = result or stop", header)
    (project / "values.txt").write_bytes(b"first\n\nlast")
    assert execute(project, corrected) == ["first", "", "last"]

    ordinary = """def inputs() -> list[str] raise IoError:
    return (read_text("values.txt") or raise).splitlines()


def main():
    for result in inputs():
        line = result or stop
        print(line)
"""
    refused(project, ordinary, "end the program there:      inputs() or stop")


def test_another_lookup_and_reader(project: Path):
    """Different crates expose the same borrowed lookup and fallible iteration rules."""
    source = """from rust.csv import Reader
from rust.hashbrown import HashSet


def main():
    seen: HashSet[str] = HashSet()
    reader = Reader.from_path("items.csv") or stop
    prices = {"tea": 2, "milk": 0}
    for row in reader.records() or stop:
        item = row.get(0)
        assert item is not None
        print(seen.contains(item), prices.pop(item, None))
        seen.insert(item)
"""
    (project / "items.csv").write_text("name\ntea\nmilk\ntea\n", encoding="utf-8")
    assert execute(project, source) == ["False 2", "False 0", "True None"]
    refused(project, source.replace("contains(item)", "contains(1)"), "str")
    misplaced = source.replace(
        "for row in reader.records() or stop:",
        "for result in reader.records():\n        row = result or stop",
    )
    refused(project, misplaced, "for row in reader.records() or stop:")


EXTENSIONS = """//! Text and borrowed data supplied independently of the application crates.

/// The first character's width for an ASCII-only display.
pub trait DisplayWidth {
    /// The number of columns to display.
    fn width(&self) -> usize { 1 }
}

impl DisplayWidth for str {}

/// A character iterator with an unrelated method of the same name.
pub struct Letters(std::str::Chars<'static>);

impl Letters {
    /// A fixed short sample.
    pub fn new() -> Self { Self("abc".chars()) }

    /// A shadowing method, not a character collection.
    pub fn collect(self) -> String { "wrong".to_owned() }
}

impl Iterator for Letters {
    type Item = char;
    fn next(&mut self) -> Option<char> { self.0.next() }
}

/// A string borrowed from a record.
pub struct Label<'a>(pub &'a str);

impl std::ops::Index<i64> for Label<'_> {
    type Output = i64;
    fn index(&self, _: i64) -> &i64 { &123 }
}

/// A reader that borrows the data it was given.
pub struct Sample<T>(T);

impl<'a> Sample<&'a str> {
    /// Stores the borrowed text.
    pub fn examine(value: &'a str) -> Self { Self(value) }

    /// The label on the sample.
    pub fn label(&self) -> Label<'a> { Label(self.0) }
}

/// A text extension independent of the width and normalization traits.
pub trait Reversed {
    /// The text in reverse order.
    fn backwards(&self) -> String;
}

impl Reversed for str {
    fn backwards(&self) -> String { self.chars().rev().collect() }
}
"""


def test_borrowed_extension_and_ambiguity(project: Path):
    """A default method still conflicts with an explicitly declared one from another trait."""
    crate = project / "samples"
    (crate / "src").mkdir(parents=True)
    (crate / "Cargo.toml").write_text(
        '[package]\nname = "samples"\nversion = "0.0.0"\nedition = "2021"\n',
        encoding="utf-8",
    )
    (crate / "src/lib.rs").write_text(EXTENSIONS, encoding="utf-8")
    with (project / "Cargo.toml").open("a", encoding="utf-8") as manifest:
        manifest.write('\n[dependencies.samples]\npath = "samples"\n')
    code = """from rust.samples import Letters, Reversed, Sample
from rust.unicode_width import UnicodeWidthStr


def main():
    name = "tea"
    sample = Sample.examine(name)
    text = sample.label()[0]
    print(text.backwards(), text.width())
    chars: str = Letters().collect()
    print(chars)
"""
    assert execute(project, code) == ["aet 3", "abc"]
    conflict = code.replace("Reversed, Sample", "Reversed, Sample, DisplayWidth")
    refused(project, conflict, "provide `width`")
    refused(project, code.replace("Reversed, ", ""), "str has no `backwards`")

    loan = """from rust.samples import Sample


def main():
    text = "hello" + str(3)
    sample = Sample.examine(text)
    first = sample.label()
    text += "world"
    print(first[0], text)
"""
    assert execute(project, loan) == ["hello3 hello3world"]
    dynamic = loan.replace("print(first[0]", "i = 0\n    print(first[i]")
    refused(project, dynamic, "literal number of a public tuple field")
    temporary = loan.replace("examine(text)", 'examine("tea" + str(3))')
    assert execute(project, temporary) == ["tea3 hello3world"]
