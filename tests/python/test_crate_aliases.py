"""A short public type name must select the same Rust type as the constructor and methods."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import cargo_build, to_rust
from test_crate_checks import PACKAGE, check

LIBRARY = """use std::marker::PhantomData;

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
    (dependency / "src/lib.rs").write_text(LIBRARY)
    manifest = PACKAGE + '\n[workspace]\n[dependencies]\nsheets = { path = "sheets" }\n'
    (tmp_path / "Cargo.toml").write_text(manifest)
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    return tmp_path / "src/main.crn"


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
