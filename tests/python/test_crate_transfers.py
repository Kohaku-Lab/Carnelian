"""A consuming Rust call needs the object itself, not an extra pointer to it."""

import os
import subprocess
from pathlib import Path

import pytest
from crates import LIBRARY, cargo_build, to_rust
from test_crate_checks import PACKAGE, check

PROVIDER = """pub struct Parcel(i64);
impl Clone for Parcel {
    fn clone(&self) -> Self { panic!("a transfer is not a clone") }
}
impl Parcel {
    pub fn new(n: i64) -> Self { Self(n) }
    pub fn add(self, n: i64) -> Self { Self(self.0 + n) }
    pub fn amount(&self) -> i64 { self.0 }
    pub fn reset(&mut self) { self.0 = 0; }
}
pub fn unpack(value: Parcel) -> i64 { value.0 }
pub fn optional(value: Option<Parcel>) -> i64 { value.map_or(0, |p| p.0) }
pub fn inspect(value: Option<&Parcel>) -> i64 { value.map_or(-1, |p| p.0) }
pub fn inspect_any<T>(value: Option<&T>) -> bool { value.is_some() }
pub fn sum_opt(xs: Option<&[i64]>) -> i64 { xs.map_or(-1, |items| items.iter().sum()) }
pub fn sum_vector(xs: Option<Vec<i64>>) -> i64 { xs.map_or(-1, |items| items.iter().sum()) }
pub fn size(s: Option<&String>) -> i64 { s.map_or(-1, |v| v.len() as i64) }
pub fn width(s: Option<&str>) -> i64 { s.map_or(-1, |v| v.len() as i64) }
pub type Label<'a> = &'a String;
pub fn label_length(s: Option<Label<'_>>) -> i64 { size(s) }
pub fn parcel_count(xs: Option<&[Parcel]>) -> i64 { xs.map_or(0, |p| p.len() as i64) }
pub fn numbers<T>(v: Option<&T>) -> bool {
    v.is_some() && std::any::type_name::<T>() == std::any::type_name::<Vec<i64>>()
}
pub fn bump(value: Option<&mut Parcel>) {
    if let Some(p) = value { p.0 += 1; }
}

#[derive(Clone, Copy)]
pub struct Stamp(i64);
impl Stamp {
    pub fn new(n: i64) -> Self { Self(n) }
    pub fn reset(&mut self) { self.0 = 0; }
}
pub fn number(value: Option<Stamp>) -> i64 { value.map_or(0, |s| s.0) }
"""

HEADER = """from rust.parcels import Parcel, unpack, optional, Stamp, number
from rust.std.sync import Arc


"""


@pytest.fixture
def package(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """A data type with an observable clone, a copyable set and two builder methods."""
    (tmp_path / "src").mkdir()
    (tmp_path / "src/main.rs").write_text("fn main() {}")
    (tmp_path / "parcels/src").mkdir(parents=True)
    (tmp_path / "parcels/src/lib.rs").write_text(PROVIDER, encoding="utf8")
    (tmp_path / "parcels/Cargo.toml").write_text(PACKAGE.replace('"shop"', '"parcels"'))
    manifest = PACKAGE + f"""[workspace]
[dependencies]
parcels = {{ path = "parcels" }}
carnelian-std = {{ path = "{LIBRARY}", features = ["own"] }}
chrono = "=0.4.46"
clap = "=4.6.10"
"""
    (tmp_path / "Cargo.toml").write_text(manifest, encoding="utf8")
    subprocess.run(["cargo", "fetch", "--quiet"], cwd=tmp_path, check=True)
    monkeypatch.setenv("CARGO_NET_OFFLINE", "true")
    return tmp_path


def execute(folder: Path, program: str) -> subprocess.CompletedProcess:
    """Compile with warnings denied before checking any runtime stop."""
    source = folder / "src/main.crn"
    source.write_text(program, encoding="utf8")
    source.with_suffix(".rs").write_text(to_rust(source), encoding="utf8")
    target = cargo_build(folder, "--offline")
    binary = "shop.exe" if os.name == "nt" else "shop"
    return subprocess.run([target / binary], capture_output=True, timeout=10, text=True)


def test_transfer_and_handle(package: Path):
    """Real values move once, whereas a parameter that takes an Arc gets the same Arc."""
    code = HEADER + """from rust.clap import Command
from rust.chrono import Weekday, WeekdaySet


def deliver(value: own Parcel) -> int:
    return unpack(value.add(3))


def count(days: WeekdaySet) -> int:
    return days.len() + days.len()


def label(item: own Command) -> str:
    return item.version("2").get_name()


def main():
    parcel = Parcel(4)
    print(deliver(parcel))
    token = Arc(9)
    print(Arc.ptr_eq(token, token))
    held = Arc.into_inner(token)
    assert held is not None
    print(held)
    print(count(WeekdaySet.single(Weekday.Mon)))
    print(label(Command("store")))
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == ["7", "True", "9", "2", "store"]


def test_optional_input(package: Path):
    """Copying a present stamp preserves all of its aliases, unlike transferring a parcel."""
    code = HEADER + """def read(x: Stamp | None) -> int:
    return number(x)


def main():
    s = Stamp(8)
    x: Stamp | None = s
    print(number(x), read(x), number(s))
    s.reset()
    print(read(x), read(None), optional(Parcel(2)))
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == ["8 8 8", "0 0 2"]


def test_borrow_optional_object(package: Path):
    """Rust borrows the same object in an owned option or through a shared handle."""
    code = HEADER + """from rust.parcels import inspect, inspect_any, bump, sum_opt


def direct(value: own Parcel | None):
    print(inspect(value), inspect_any(value))
    bump(value)
    print(inspect(value))


def shared(value: Parcel | None):
    print(inspect(value))


def total(values: own list[int] | None):
    print(sum_opt(values))


def main():
    direct(Parcel(7))
    direct(None)
    item = Parcel(4)
    shared(item)
    item.reset()
    shared(item)
    shared(None)
    total([2, 3])
    total(None)
    alias: Parcel | None = item
    bump(alias)
    print(item.amount())
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == [
        "7 True",
        "8",
        "-1 False",
        "-1",
        "4",
        "0",
        "-1",
        "5",
        "-1",
        "1",
    ]


def test_optional_slice(package: Path):
    """Borrowing a slice observes the current contents through every name for the list."""
    code = HEADER + """from rust.parcels import sum_opt, sum_vector


def total(values: list[int] | None):
    print(sum_opt(values), sum_vector(values))


def main():
    items = [1, 2]
    alias: list[int] | None = items
    total(alias)
    items.append(3)
    print(sum_opt(alias))
    total(alias)
    total(None)
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == ["3 3", "6", "6 6", "-1 -1"]


def test_optional_reference(package: Path):
    """The Rust parameter determines whether the referent is a String, a str or a number."""
    code = HEADER + """from rust.parcels import inspect_any, size, width, label_length, numbers


def show(s: str | None, n: int | None):
    print(size(s), width(s), inspect_any(s), inspect_any(n))


def main():
    show("tea", 4)
    show(None, None)
    print(size("milk"), inspect_any(7), label_length("tea"), numbers([2]))
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == ["3 3 True True", "-1 -1 False False", "4 True 3 True"]


def test_transfer_known_present(package: Path):
    """The sole owner of a present optional moves it once without retaining a second handle."""
    code = HEADER + """def deliver(value: own Parcel | None):
    print(optional(value))


def main():
    parcel: Parcel | None = Parcel(7)
    deliver(parcel)
"""
    result = execute(package, code)
    assert result.returncode == 0 and not result.stderr, result.stderr
    assert result.stdout.splitlines() == ["7"]


def test_read_only_option(package: Path):
    """An optional Rust write also needs permission from the caller."""
    source = HEADER + """from rust.parcels import bump, parcel_count


def inspect_items(values: list[Parcel] | None):
    print(parcel_count(values))


def update(value: Parcel | None):
    bump(value)
"""
    (package / "src/main.crn").write_text(source, encoding="utf8")
    error = check(package, "src/main.crn")
    assert error.returncode == 1 and "mutable" in error.stderr, error.stderr
    assert "a slice of Parcel needs the values stored together" in error.stderr


def test_invalid_transfers(package: Path):
    """Reject borrowed inputs, later reads, a second loop round and a consumed chain prefix."""
    cases = [
        ("def take(x: view Parcel):\n    print(unpack(x))", "own Parcel"),
        ("def take(x: view Parcel):\n    print(optional(x))", "own Parcel"),
        ("def take(x: view Parcel):\n    print(x.add(1).amount())", "own Parcel"),
        (
            "def main():\n    x = Parcel(1)\n    print(unpack(x))\n    print(x.amount())",
            "used later",
        ),
        (
            "def main():\n    x = Parcel(1)\n    for i in range(2):\n"
            "        print(x.add(i).amount())",
            "used later",
        ),
        (
            "def main():\n    x = Parcel(1).add(1)\n    y = x.add(2)\n"
            "    print(x.amount(), y.amount())",
            "used later",
        ),
    ]
    for body, why in cases:
        (package / "src/main.crn").write_text(HEADER + body + "\n", encoding="utf8")
        error = check(package, "src/main.crn")
        assert error.returncode == 1 and why in error.stderr, (body, error.stderr)


def test_list_alias(package: Path):
    """A hidden second owner stops the transfer at the source line, never by cloning."""
    code = HEADER + """def main():
    x = Parcel(1)
    held = [x]
    print(unpack(x))
    print(held[0].amount())
"""
    (package / "src/main.crn").write_text(code, encoding="utf8")
    error = check(package, "src/main.crn")
    assert error.returncode == 1 and "`held` may already have been given away" in error.stderr
