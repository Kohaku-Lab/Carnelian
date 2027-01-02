"""Reading a Rust index borrows the receiver, just like a shared method."""

import os
import subprocess
from pathlib import Path

from crates import cargo_build, to_rust
from test_crate_aliases import table as table
from test_crate_checks import check
from test_run import run


def test_index_widths(tmp_path: Path):
    """Integer keys and small floats obey the same widths as a get call."""
    source = """from rust.std.collections import HashMap, VecDeque


def main():
    m = HashMap[i32, str]()
    m.insert(1, "ok")
    m.insert(-1, "neg")
    print(m.get(-1), m[-1])
    q = VecDeque[f32]()
    q.push_back(f32(2.5))
    f = HashMap[str, f32]()
    f.insert("a", f32(1.5))
    print(m.get(1), m[1], f["a"], q[0])
"""
    for size in ("i64", "i32", "bigint"):
        code, output, notes = run(tmp_path, source, "", "--int", size)
        assert code == 0 and output == "neg neg\nok ok 1.5 2.5\n", notes
        assert notes in ("", f"main.crn: int={size}, float=f64 (command line)\n"), notes


INTEGERS = ("i8", "i16", "i32", "i64", "u8", "u16", "u32", "u64", "usize", "bigint")


def test_get_and_index(tmp_path: Path):
    """Compare both spellings across widths and each way of supplying a key."""
    lines = ["from rust.std.collections import HashMap", ""]
    keys = [
        *((ty, "1", "local + 0") for ty in INTEGERS),
        ("str", '"a"', 'local + ""'),
        ("bytes", 'b"a"', 'local + b""'),
    ]
    expected = []
    calls = []
    for ty, literal, expression in keys:
        limit = f"LIMIT_{ty.upper()}"
        calls.append(f"    read_{ty}({literal})")
        lines.extend(
            [
                f"{limit}: {ty} = {literal}",
                "",
                f"def read_{ty}(borrowed: {ty}):",
                f"    local: {ty} = {literal}",
                f"    m = HashMap[{ty}, bigint]()",
                f"    m.insert({literal}, bigint(42))",
            ]
        )
        inputs = [literal, "local", limit, expression, "borrowed"]
        if ty.startswith("i") or ty == "bigint":
            lines.append("    m.insert(-1, bigint(42))")
            inputs.append("-1")
        for key in inputs:
            lines.append(f"    print(m.get({key}), m[{key}])")
            expected.append("42 42")
        lines.append("")

    lines.extend(["def main():", *calls])
    code, out, err = run(tmp_path, "\n".join(lines) + "\n")
    assert code == 0 and out.splitlines() == expected, err


CAPTURES = r"""from rust.regex import Regex


def main():
    pattern = Regex(r"(?P<name>\w+): (\d+)") or stop
    text = "tea: 12, milk: 5"
    parts = pattern.captures(text)
    if parts is not None:
        print(parts[1], parts["name"], parts[2])
    for hit in pattern.captures_iter(text):
        name = hit["name"]
        print(name, hit[2])
    print([hit[1] for hit in pattern.captures_iter(text)])
"""


def test_captures(tmp_path: Path):
    """Both key types work on optional matches, loop items and comprehension items."""
    for width in ("i64", "i32", "bigint"):
        status, output, notes = run(tmp_path, CAPTURES, "", "--int", width)
        assert status == 0 and output == "tea tea 12\ntea 12\nmilk 5\n['tea', 'milk']\n", notes


def test_json_index(tmp_path: Path):
    """A generic index constrained by a trait can lend the receiver type back."""
    code = """from rust.serde_json import from_str, Value


def main():
    doc = from_str[Value]('[{"name":"tea"},{"name":"milk"}]') or stop
    print(doc[0]["name"].as_str(), doc[1]["name"].as_str())
    first = doc[0]
    print(first["name"].as_str(), first["missing"].is_null())
    items = doc.as_array()
    if items is not None:
        for item in items:
            print(item["name"].as_str())
"""
    for size in ("i64", "bigint"):
        status, output, notes = run(tmp_path, code, "", "--int", size)
        assert status == 0 and output == "tea milk\ntea True\ntea\nmilk\n", notes


def test_standard_index(tmp_path: Path):
    """Standard collections take the same key as get, including a text key on a field."""
    code = """from rust.std.collections import HashMap, BTreeMap, VecDeque


class Catalog:
    names: HashMap[str, str]


def main():
    catalog = Catalog(HashMap())
    catalog.names.insert("t", "tea")
    ids = BTreeMap[int, str]()
    ids.insert(1, "milk")
    queue = VecDeque[int]()
    queue.push_back(7)
    print(catalog.names["t"], ids[1], queue[0])
"""
    assert run(tmp_path, code) == (0, "tea milk 7\n", "")


ROWS = """use std::{collections::HashMap, ops::Index};

pub struct Cells<K>(std::marker::PhantomData<K>);
impl<K> Cells<K> {
    pub fn new() -> Self { Self(std::marker::PhantomData) }
    pub fn get(&self, _: &K) -> i64 { 7 }
}
impl<K> Index<&K> for Cells<K> {
    type Output = i64;
    fn index(&self, _: &K) -> &i64 { &7 }
}

pub struct Letter(char);
impl Letter {
    pub fn new() -> Self { Self('z') }
    pub fn get(&self, _: char) -> char { self.0 }
}
impl Index<char> for Letter {
    type Output = char;
    fn index(&self, _: char) -> &char { &self.0 }
}

pub struct Row(String);
impl Index<usize> for Row {
    type Output = str;
    fn index(&self, _: usize) -> &str { &self.0 }
}

impl Row {
    pub fn read(&self, _: i64) -> &str { &self.0 }
}
impl Index<bool> for Row {
    type Output = [u8];
    fn index(&self, _: bool) -> &[u8] { self.0.as_bytes() }
}

pub struct Table(HashMap<String, Row>);
impl Table {
    pub fn new() -> Self { Self([("a".into(), Row("tea".into()))].into()) }
    pub fn rows(&self) -> &HashMap<String, Row> { &self.0 }
    pub fn get(&self, _: usize) -> &Row { &self.0["a"] }
    pub fn row(&self) -> &Row { println!("row"); &self.0["a"] }
    pub fn change(&mut self) -> i64 { println!("key"); self.0.clear(); 0 }
}
impl Index<usize> for Table {
    type Output = Row;
    fn index(&self, _: usize) -> &Row { &self.0["a"] }
}
"""

READ_ROWS = """from rust.sheets import Table, Letter, Cells


def read_keys(name: str, code: bytes):
    words = Cells[str]()
    keys = Cells[bytes]()
    print(words.get(name), words[name], keys.get(code), keys[code])


def get_t() -> Table:
    print("table")
    return Table()


def get_k() -> int:
    print("index")
    return 0


def main():
    read_keys("tea", b"tea")
    print(get_t()[get_k()][0])
    data = Table()
    other = Table()
    print(data.row()[other.change()])
    print(data[0][0], data.rows()["a"][0])
    row = data[0]
    print(row.read(0), len(row[True]))
    print(data.get(0)[0], data[0][0])
    letter = Letter()
    print(letter.get("z"), letter["z"])
    names = Cells[str]()
    codes = Cells[bytes]()
    print(names.get("a"), names["a"], codes.get(b"a"), codes[b"a"])
"""


def test_borrowed_index(table: Path):  # noqa: F811
    """Read a non-Clone row once before the key, without changing the borrowed owner."""
    folder = table.parents[1]
    (folder / "sheets/src/lib.rs").write_text(ROWS)
    table.write_text(READ_ROWS)
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(folder, "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    expected = "7 7 7 7\ntable\nindex\ntea\nrow\nkey\ntea\ntea tea\ntea 3\ntea tea\nz z\n7 7 7 7\n"
    assert subprocess.check_output([target / name], text=True) == expected

    for source in ["t[0]", "t.row()"]:
        for statement in [f"return {source}", f"r = {source}\n    return r"]:
            header = "from rust.sheets import Table, Row\n\ndef bad() -> Row:\n"
            code = f"{header}    t = Table()\n    {statement}\n"
            table.write_text(code)
            result = check(folder, "src/main.crn")
            assert result.returncode and "does not leave" in result.stderr, result.stderr

    for receiver in ('data.rows()["a"]', "data.row()", "data[0]"):
        for suffix in ["[data.change()]", ".read(data.change())"]:
            code = READ_ROWS.replace("data.row()[other.change()]", receiver + suffix)
            table.write_text(code)
            result = check(folder, "src/main.crn")
            assert result.returncode and "borrowed" in result.stderr, result.stderr
            assert "this is a bug" not in result.stderr, result.stderr
