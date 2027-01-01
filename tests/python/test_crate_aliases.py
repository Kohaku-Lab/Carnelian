"""A short public type name must select the same Rust type as the constructor and methods."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import LIBRARY, cargo_build, to_rust
from test_crate_checks import PACKAGE, check

SHEETS = """use std::marker::PhantomData;

pub struct Sorted;
pub struct Unordered;
pub mod other {
    pub struct Sorted;
}

pub type Id = u32;
pub type DefaultIx = Id;
pub trait Accepted {}
impl Accepted for Sorted {}
pub struct Table<K, V, Order = Sorted, Ix = DefaultIx>(PhantomData<(K, V, Order, Ix)>);

impl<K,V> Table<K,V> {
    pub fn new() -> Self { Self(PhantomData) }
}

impl<K,V,M: Accepted,I> IntoIterator for Table<K,V,M,I> {
    type Item = i64;
    type IntoIter = std::iter::Once<i64>;
    fn into_iter(self) -> Self::IntoIter { std::iter::once(42) }
}

pub struct Prices { label: String, cents: i64, code: u8 }
impl Prices {
    pub fn new() -> Self { Self { label: "Tea".to_string(), cents: 42, code: 253 } }
    pub fn change(&mut self) -> i64 { self.label = "Milk".to_string(); 0 }
    pub fn get(&self) -> &Self { self }
}
impl std::ops::Index<u8> for Prices {
    type Output = u8;
    fn index(&self, _: u8) -> &u8 { &self.code }
}
impl std::ops::Index<i64> for Prices {
    type Output = String;
    fn index(&self, _: i64) -> &String { &self.label }
}
impl std::ops::Index<bool> for Prices {
    type Output = i64;
    fn index(&self, _: bool) -> &i64 { &self.cents }
}

pub type Report<K,V,Ix=DefaultIx> = Table<K,V,Sorted,Ix>;
pub type Fixed<K,V> = Table<K,V,Sorted,u32>;
pub type Wrong<K,V> = Table<K,V,Unordered>;
pub type Namesake<K,V> = Table<K,V,other::Sorted>;
pub type Swapped<K,V> = Table<V,K,Sorted>;
pub type Narrow<K,V,Ix=u16> = Table<K,V,Sorted,Ix>;

pub struct Boxed<T=(),M=Sorted>(PhantomData<(T,M)>);
pub type Other<T=u32,M=Sorted> = Boxed<T,M>;
pub struct Mixed<T,M=Sorted,U=()>(PhantomData<(T,M,U)>);
pub type Interleaved<T,M=Sorted,U=()> = Mixed<T,M,U>;
pub struct Twin<K,V=K>(PhantomData<(K,V)>);
pub fn pair() -> Twin<String> { Twin(PhantomData) }
pub fn twin(_: &Twin<String,String>) -> i64 { 7 }
pub fn unknown<M>(_: &Table<String,i64,M>) -> i64 { 8 }
pub struct Reader<T>(PhantomData<T>);
pub struct Page<T=fn(i64)->i64>(T);
pub fn page() -> Page<i64> {Page(13)}
pub fn read_page(p: &Page<i64>) -> i64 {p.0}
pub fn default_page(p: &Page) -> i64 {(p.0)(1)}
pub trait Mark {fn apply(&self, i:i64) -> i64;}
impl Mark for Page<i64> {fn apply(&self, _:i64) -> i64 {42}}
pub struct Duo<K,T=String>(K,T);
pub fn duo(word: &str) -> Duo<&str,i64> {Duo(word,8)}
pub fn accept(_: &Duo<String,i64>) -> i64 {1}
pub fn read(d:&Duo<&str,i64>) -> i64 {d.0.len() as i64}
pub fn expects_ref(_: &Duo<&String,i64>) -> i64 {2}
impl Page { pub fn apply(&self, i: i64) -> i64 {(self.0)(i)} }
impl Duo<i64> {pub fn only_here(&self) -> i64 {self.0}}
pub fn different() -> Duo<i64,bool> {Duo(1,true)}
pub fn fixed() -> Duo<i64> {Duo(2,String::new())}
pub fn nested(s: &str) -> Reader<Duo<&str,i64>> {let _=s; Reader(PhantomData)}
pub fn needs_static<T:'static>(_:T) -> i64 {3}
pub fn pair_view(s: &str) -> Duo<(&str,i64),String> {Duo((s,7),String::new())}
pub fn pair_owned(_: &Duo<(String,i64)>) -> i64 {4}
pub fn generic<K>(d: &Duo<K,i64>) -> i64 {d.1}

use std::collections::HashMap;
use std::hash::{BuildHasherDefault,DefaultHasher};
pub fn prices() -> HashMap<i64,i64,BuildHasherDefault<DefaultHasher>> {
    let mut values = HashMap::default();
    values.insert(7,11);
    values
}
pub fn read_price(m: &HashMap<i64,i64,BuildHasherDefault<DefaultHasher>>) -> i64 {m[&7]}
pub fn other_price(m: &HashMap<i64,i64>) -> i64 {m[&7]}
pub fn plain() -> HashMap<i64,i64> { HashMap::from([(7, 12)]) }
pub fn spelled() -> HashMap<i64,i64,std::hash::RandomState> { HashMap::from([(7, 13)]) }
pub fn explicit(m:&HashMap<i64,i64,std::hash::RandomState>) -> i64 {m[&7]}
pub fn data(_: Reader<&[u8]>) -> i64 { 9 }

pub fn total(_: &Report<String,i64,u32>) -> i64 { 4 }
pub fn more(_: &Report<String,i64,DefaultIx>) -> i64 { 5 }
pub fn narrow(_: &Report<String,i64,u16>) -> i64 { 6 }
pub fn wrong(_: &Wrong<String,i64>) -> i64 { 7 }
pub fn foreign() -> Namesake<String,i64> { Table(PhantomData) }
"""


@pytest.fixture
def table(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A dependency with a public marker, an index type and several near misses."""
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    dependency = tmp_path / "sheets"
    (dependency / "src").mkdir(parents=True)
    (dependency / "Cargo.toml").write_text(PACKAGE.replace('"shop"', '"sheets"'))
    (dependency / "src/lib.rs").write_text(SHEETS)
    manifest = PACKAGE + '\n[workspace]\n[dependencies]\nsheets = { path = "sheets" }\n'
    (tmp_path / "Cargo.toml").write_text(manifest)
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    return tmp_path / "src/main.crn"


@pytest.mark.parametrize(
    ("witness", "valid"),
    [
        ("impl<'text> Width<'text> for Bytes", True),
        ("impl Width<'static> for Bytes", False),
        ("impl<'text> Width<'text> for Bytes where 'text: 'static", False),
        ("impl<'text> Width<'text, bool> for Bytes", False),
        ("impl<'text> Width<'text> for Other", False),
    ],
)
def test_iterator_with_borrowed_callback_bound(table: Path, witness: str, valid: bool):
    """A default callback must work for every input lifetime, not just static text."""
    root = table.parents[1]
    library = root / "sheets/src/lib.rs"
    library.write_text("""pub trait Width<'a, Mode = ()> { fn width(text: &'a str) -> i64; }

pub struct Bytes;
pub struct Other;
WITNESS {
    fn width(text: &str) -> i64 { text.len() as i64 }
}

pub struct Widths<'a, F = Bytes>(Option<&'a str>, F);
impl<'a, F: Width<'a>> Iterator for Widths<'a, F> {
    type Item = i64;
    fn next(&mut self) -> Option<i64> { self.0.take().map(F::width) }
}

pub fn widths(text: &str) -> Widths<'_> { Widths(Some(text), Bytes) }
pub fn explicit(text: &str) -> Widths<'_, Bytes> { widths(text) }
pub fn total(it: impl Iterator<Item = i64>) -> i64 { it.sum() }
pub fn flags(it: impl Iterator<Item = bool>) -> i64 { it.count() as i64 }
""".replace("WITNESS", witness))
    code = """from rust.sheets import widths, explicit, total, flags


def main():
    text = "tea" + str(4)
    print(total(widths(text)), total(explicit("coffee")))
"""
    table.write_text(code)
    if not valid:
        wrong = check(root, "src/main.crn")
        assert wrong.returncode == 1 and "Iterator::Item" in wrong.stderr, wrong.stderr
        return

    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(root, "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "4 6\n"

    table.write_text(code.replace("total(widths", "flags(widths"))
    wrong = check(root, "src/main.crn")
    assert wrong.returncode == 1 and "Iterator::Item" in wrong.stderr, wrong.stderr


def test_forward_alias(table: Path):
    """Default indices and markers select the original constructor under both aliases."""
    table.write_text("""from rust.sheets import Report, Fixed, total, more, pair, twin


def main():
    first: Report[str, int] = Report()
    second: Fixed[str, int] = Fixed()
    print(total(first), more(second), twin(pair()))
    for number in first:
        print(number)
""")
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "4 5 7\n42\n"


def test_explicit_arguments(table: Path):
    """A readable argument wins even if the default is a function pointer."""
    header = """from rust.sheets import page, read_page, default_page
from rust.sheets import prices, read_price, other_price, Mark, duo, accept, read, expects_ref


def main():
    p = page()
    m = prices()
    word = "tea" + str(1)
    d = duo(word)
"""
    table.write_text(header + "    print(read_page(p), read_price(m), read(d))\n")
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "13 11 4\n"

    table.write_text(header + '    word += "x"\n    print(read(d), word)\n')
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    assert subprocess.check_output([target / name], text=True) == "4 tea1x\n"

    for call in ["p.apply(3)", "default_page(p)", "other_price(m)", "accept(d)", "expects_ref(d)"]:
        table.write_text(header + f"    print({call})\n")
        result = check(table.parents[1], "src/main.crn")
        assert result.returncode == 1 and "type:" in result.stderr, (call, result.stderr)


def test_default_receiver_and_nested_inputs(table: Path):
    """A non-default receiver cannot call a default method or conceal a nested loan."""
    header = """from rust.sheets import fixed, different, needs_static, nested
from rust.sheets import generic, duo, pair_view, pair_owned


def main():
    word = "tea" + str(1)
"""
    table.write_text(header + "    print(fixed().only_here(), generic(duo(word)))\n")
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "2 8\n"
    for call in [
        "different().only_here()",
        "needs_static(nested(word))",
        "pair_owned(pair_view(word))",
    ]:
        table.write_text(header + f"    print({call})\n")
        result = check(table.parents[1], "src/main.crn")
        assert result.returncode == 1 and "type:" in result.stderr, (call, result.stderr)


def test_map_defaults(table: Path):
    """Rust defaults agree in parameters, fields, results and lists, not with another hasher."""
    with (table.parents[1] / "Cargo.toml").open("a", encoding="utf-8") as file:
        file.write(f'\n[dependencies.carnelian-std]\npath = "{LIBRARY}"\nfeatures = ["own"]\n')
    code = """from rust.std.collections import HashMap
from rust.sheets import plain, spelled, prices, other_price, explicit


class Stock:
    items: HashMap[int, int]


def value(items: HashMap[int, int]) -> int:
    return explicit(items)


def make() -> HashMap[int, int]:
    return spelled()


def main():
    stock = Stock(spelled())
    maps: list[HashMap[int, int]] = [plain(), spelled()]
    print(value(spelled()), other_price(stock.items), explicit(make()))
    print(explicit(maps[0]), other_price(maps[1]))
"""
    table.write_text(code)
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "13 13 13\n12 13\n"

    for prefix in ["value(", "Stock(", "return ", "[plain(), "]:
        table.write_text(code.replace(prefix + "spelled()", prefix + "prices()"))
        result = check(table.parents[1], "src/main.crn")
        assert result.returncode == 1 and "type:" in result.stderr, (prefix, result.stderr)


def test_read_only_index(table: Path):
    """Each key selects its own result type; changing the owner leaves earlier text alone."""
    program = """from rust.sheets import Prices


def main():
    prices = Prices()
    name = prices[0]
    print(prices[prices.change()])
    k: u8 = 1
    print(name, prices[k], prices[True] + 1, prices[u8(1)])
"""
    table.write_text(program)
    table.with_suffix(".rs").write_text(to_rust(table), encoding="utf-8")
    target = cargo_build(table.parents[1], "--offline")
    name = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / name], text=True) == "Milk\nTea Milk 43 253\n"

    table.write_text(program.replace("name = prices[0]", 'name = prices["x"]'))
    result = check(table.parents[1], "src/main.crn")
    assert result.returncode and "using str as the key" in result.stderr, result.stderr
    table.write_text(program.replace("prices[prices.change()]", "prices.get()[prices.change()]"))
    result = check(table.parents[1], "src/main.crn")
    assert result.returncode and "borrowed" in result.stderr, result.stderr
    table.write_text(program + "    prices[True] = 0\n    prices[True] += 1\n")
    result = check(table.parents[1], "src/main.crn")
    assert result.returncode and result.stderr.count("read-only") == 2, result.stderr


def test_incompatible_alias(table: Path):
    """Neither a short name nor a function signature may silently select another type."""
    folder = table.parents[1]
    for name in ["Wrong", "Namesake", "Swapped", "Narrow", "Other", "Interleaved"]:
        table.write_text(f"from rust.sheets import {name}\n\ndef main():\n    x = {name}()\n")
        result = check(folder, "src/main.crn")
        assert result.returncode and f"`{name}` is another name" in result.stderr, result.stderr

    for name in ["wrong", "narrow", "foreign", "unknown"]:
        argument = "" if name == "foreign" else "x"
        table.write_text(
            f"from rust.sheets import Report, {name}\n\ndef main():\n"
            f"    x: Report[str, int] = Report()\n    {name}({argument})\n"
        )
        result = check(folder, "src/main.crn")
        assert result.returncode and "non-default type arguments" in result.stderr, result.stderr

    for size in ["u32", "u16"]:
        table.write_text(
            "from rust.sheets import Report\n\ndef main():\n"
            f"    x: Report[str, int, {size}] = Report()\n"
        )
        result = check(folder, "src/main.crn")
        assert result.returncode and "default trailing types" in result.stderr, result.stderr
