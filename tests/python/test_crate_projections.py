"""Projected callback arguments and constrained implementations from an independent library."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import cargo_build, to_rust
from test_crate_checks import PACKAGE, check

LIB = """use std::ops::Add;

pub struct Scale<T>(T);
impl Scale<i64> {
    pub fn new() -> Self { Self(21) }
    pub fn base(&self) -> i64 {self.0}
    pub fn bump(&mut self) {self.0 += 1;}
}

#[derive(Clone, Copy)]
pub struct Reading<'a,T>(&'a T);
impl<'a,T> Reading<'a,T> {
    pub fn value(&self) -> &'a T { self.0 }
}

pub trait Source {
    type Reading;
    fn read(self) -> Self::Reading;
}
impl<'a,T:'a> Source for &'a Scale<T> {
    type Reading = Reading<'a,T>;
    fn read(self) -> Self::Reading { Reading(&self.0) }
}

pub trait Amount {}
impl<T> Amount for T where T: std::fmt::Debug + Copy + Default + Add<T, Output=T> {}
pub trait Unsupported {}
impl<T> Unsupported for T where T: Add<T, Output=T> + AsRef<str> {}

pub fn inspect<S,F,T>(source:S, mut weight:F) -> T
where S: Source, F:FnMut(S::Reading)->T, T: Amount {weight(source.read())}
pub fn watch<S,F>(source:S, mut see:F)
where S: Source, F:FnMut(S::Reading) {see(source.read());}

pub fn echo<S,F>(s:S, mut f:F) -> S::Reading
where S:Source, F:FnMut(S::Reading)->S::Reading { f(s.read()) }
pub fn project<S,F,T>(s:S, mut f:F) -> T
where S:Source, F:FnMut(S::Reading)->T { f(s.read()) }

pub struct Byte(u8);
impl Byte {pub fn new() -> Self {Self(5)}}
impl Source for &Byte {
    type Reading = u8;
    fn read(self) -> u8 {self.0}
}

pub struct Fixed(i64);
impl Fixed {pub fn new() -> Self {Self(42)}}
impl Source for &'static Fixed {
    type Reading = i64;
    fn read(self) -> i64 {self.0}
}

pub trait Decode<'input> {}
impl<'input> Decode<'input> for Byte {}
impl Decode<'static> for Fixed {}
impl<'input: 'static> Decode<'input> for Both {}
impl<'input> Decode<'input> for Missing where 'input: 'static {}
impl<'input> Decode<'input> for Reading<'input, i64> {}
pub fn decode<'a, T: Decode<'a>>(text: &'a str, _: T) -> i64 {text.len() as i64}

pub struct View<'a>(pub &'a str);
pub type Eternal = View<'static>;
impl<'d> Decode<'d> for Eternal {}
pub fn view(text:&str)->View<'_> {View(text)}
pub fn take<'d,T:Decode<'d>>(text:&'d str,_:&T)->i64 {text.len() as i64}
pub fn whole<'a:'static>(text:&'a str)->i64 {text.len() as i64}
pub fn timeless<'a,S,F>(s:S,text:&'a str,f:F)->i64
where S:Source,F:FnOnce(S::Reading)->i64,'a:'static {f(s.read()) + text.len() as i64}
pub trait Input<'a> {type Out;}
impl<'a> Input<'a> for Byte {type Out=View<'a>;}
pub fn load<'a,T:Input<'a,Out=View<'static>>>(text:&'a str,_:&T)->i64 {text.len() as i64}

pub trait Query<M=()> {type Reading; fn give(self)->Self::Reading;}
impl Query<Fixed> for Fixed {
    type Reading = i64;
    fn give(self) -> i64 {self.0}
}
pub type Alias = Fixed;
pub fn ask<S,F>(s:S, mut f:F) -> i64
where S:Query, F:FnMut(S::Reading)->i64 { f(s.give()) }

pub struct Both { _private: bool }
impl Both {pub fn new() -> Self {Self {_private: true}}}
impl Source for Both {
    type Reading = i64;
    fn read(self) -> Self::Reading {1}
}
impl Source for &Both {
    type Reading = i64;
    fn read(self) -> Self::Reading {2}
}

#[derive(Clone, Copy, Debug)]
pub struct Missing(i64);
impl Missing {pub fn new() -> Self {Self(1)}}
impl Add for Missing {
    type Output = Self;
    fn add(self, other: Self) -> Self {Self(self.0 + other.0)}
}
pub fn amount<T:Amount>(_:T) -> i64 {1}
pub fn unsupported<T:Unsupported>(_:T) -> i64 {2}
"""

HEADER = """from rust.sensor import inspect, watch, Scale, Both, Reading, decode
from rust.sensor import Missing, amount, unsupported, echo, project, ask, Fixed, Alias, Byte


def main():
    device: Scale[int] = Scale()
"""


@pytest.fixture
def source(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """An offline library and executable in one Cargo package tree."""
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    crate = tmp_path / "sensor"
    (crate / "src").mkdir(parents=True)
    (crate / "src/lib.rs").write_text(LIB)
    (crate / "Cargo.toml").write_text(PACKAGE.replace('"shop"', '"sensor"'))
    (tmp_path / "Cargo.toml").write_text(
        PACKAGE + '\n[workspace]\n[dependencies]\nsensor = { path = "sensor" }\n'
    )
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    return tmp_path / "src/main.crn"


def test_concrete_input(source: Path):
    """A named owner remains usable after a callback reads a borrowed value."""
    source.write_text(
        HEADER
        + "    price = inspect(device, lambda reading: reading.value())\n"
        + "    print(price, device.base(), amount(1.0))\n"
    )
    source.with_suffix(".rs").write_text(to_rust(source), encoding="utf-8")
    target = cargo_build(source.parents[1], "--offline")
    binary = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / binary], text=True) == "21 21 1\n"


def test_lifetime_restrictions(source: Path):
    """A local borrow cannot satisfy a static requirement hidden in an alias, bound or equality."""
    imports = "from rust.sensor import whole, timeless, take, load, view\n"
    header = imports + HEADER + '    text = "tea" + str(1)\n'
    for call in [
        "take(text, view(text))",
        "whole(text)",
        "timeless(device, text, lambda r: r.value())",
        "load(text, Byte())",
    ]:
        source.write_text(header + f"    print({call})\n")
        rejected = check(source.parents[1], "src/main.crn")
        assert rejected.returncode == 1 and "type:" in rejected.stderr, (call, rejected.stderr)


def test_trait_lifetime(source: Path):
    """A trait for every input lifetime accepts local data, unlike a restricted implementation."""
    source.write_text(HEADER + '    text = "tea"\n    print(decode(text, Byte()))\n')
    source.with_suffix(".rs").write_text(to_rust(source), encoding="utf-8")
    target = cargo_build(source.parents[1], "--offline")
    binary = "shop.exe" if os.name == "nt" else "shop"
    assert subprocess.check_output([target / binary], text=True) == "3\n"

    for name in ["Fixed", "Both", "Missing"]:
        source.write_text(HEADER + f'    text = "tea"\n    print(decode(text, {name}()))\n')
        rejected = check(source.parents[1], "src/main.crn")
        assert rejected.returncode == 1 and "Decode" in rejected.stderr, (name, rejected.stderr)


def test_unproved_inputs(source: Path):
    """Unknown owners, competing impls, escaped borrows and missing bounds are rejected."""
    for statement, reason in [
        ("inspect(Scale(), lambda r: r.value())", "first argument"),
        ("either = Both()\n    inspect(either, lambda n: n)", "more than one"),
        (
            "saved: list[Reading[int]] = []\n    watch(device, lambda r: saved.append(r))",
            "nobody else can keep it",
        ),
        ("print(echo(device, lambda r: r).value())", "only be read inside"),
        ("print(project(device, lambda r: r).value())", "cannot be returned"),
        ("watch(device, lambda r: device.bump())", "still borrowed"),
        ("one = Byte()\n    print(inspect(one, lambda r: r))", "cannot determine"),
        ("one = Fixed()\n    print(inspect(one, lambda r: r))", "sensor::Source"),
        ("one = Alias()\n    print(ask(one, lambda r: r))", "sensor::Query"),
        ("print(amount(Missing()))", "Amount"),
        ("print(unsupported(1))", "Unsupported"),
    ]:
        source.write_text(HEADER + "    " + statement + "\n")
        rejected = check(source.parents[1], "src/main.crn")
        assert rejected.returncode == 1 and reason in rejected.stderr, (statement, rejected.stderr)
