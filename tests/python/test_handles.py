"""The names and constructors of class data and handles in Rust."""

import os
import subprocess
import sys
from pathlib import Path

import pytest
from crates import build, to_rust


@pytest.mark.parametrize(
    ("model", "host"),
    [
        (
            """class Player:
    points: int = 3

    def win(mutable self):
        self.points += 1


class PlayerRef:
    player: Player


def read(other: PlayerRef) -> int:
    return other.player.points
""",
            """let data = Player::default();
    assert_eq!(data.points, 3);
    let first = PlayerRef::from(data);
    let second = first.clone();
    first.win();
    assert_eq!(second.borrow().points, 4);
    assert_eq!(second, PlayerRef::new(4));
    assert_eq!(format!("{second:?}"), "Player { points: 4 }");
    let other = PlayerRef_::new(second);
    assert_eq!(read(&other.into()), 4);""",
        ),
        (
            """class Pair[T]:
    left: T
    right: T

    def __init__(self, value: T):
        self.left = value
        self.right = value
""",
            """let data: Pair<i64> = Pair::new(&5);
    assert_eq!(data.left, 5);
    assert_eq!(data.right, 5);
    let shared = PairRef::new(&5);
    assert_eq!(shared, PairRef::from(data));""",
        ),
    ],
    ids=["collision", "generic"],
)
def test_rust_constructs_data_and_handles(tmp_path: Path, model, host):
    """The caller can keep data by value or share changes between handles."""
    source = tmp_path / "model.crn"
    source.write_text(model, encoding="utf-8")
    rust = f"pub mod model {{\n{to_rust(source)}\n}}\nuse model::*;\nfn main() {{\n    {host}\n}}"
    binary = build("handles", {"caller": rust})["caller"]
    subprocess.run([binary], check=True)


def test_class_handles_share_a_definition_and_copy_trait_objects(tmp_path: Path):
    """A shallow handle copy aliases the object, while clone through a trait is independent."""
    source = tmp_path / "limits.crn"
    source.write_text(
        """trait Rule:
    def allows(self, value: int) -> bool


class Limit(Rule):
    most: int

    def allows(self, value: int) -> bool:
        return value <= self.most


class RuleCopy:
    first: any Rule

    def boxed_rule(self) -> any Rule:
        return clone(self.first)
""",
        encoding="utf-8",
    )
    generated = to_rust(source)
    assert "pub type LimitRef = crn::Ref<Limit>;" in generated
    assert "pub type RuleCopyRef = crn::Ref<RuleCopy>;" in generated
    assert generated.count("pub struct Ref<T>") == 1
    assert "Box<dyn Rule>" not in generated
    host = """
use limits::*;
fn main() {
    let rule = LimitRef::new(3);
    let both = RuleCopyRef::new(std::rc::Rc::new(rule.clone()));
    let copy = both.boxed_rule();
    rule.borrow_mut().most = 1;
    assert!(!both.borrow().first.allows(3));
    assert!(copy.allows(3));
}
"""
    rust = f"pub mod limits {{\n{generated}\n}}\n{host}"
    binary = build("handles", {"limits": rust})["limits"]
    subprocess.run([binary], check=True)


def test_rust_calls_an_inherent_method_and_an_empty_trait_method(tmp_path: Path):
    """A public special method and the trait's own visibility work in another module."""
    source = tmp_path / "sink.crn"
    source.write_text(
        """from rust.std.io import Write


class Sink(Write):
    name: str

    def __str__(self) -> str:
        return self.name

    def write(mutable self, buf: bytes) -> usize raise IoError:
        return usize(0)

    def flush(mutable self) raise IoError:
        pass
""",
        encoding="utf-8",
    )
    host = """
use std::io::Write;
fn main() {
    let mut sink = model::SinkRef::new("tea".to_owned());
    assert_eq!(sink.text(), "tea");
    assert_eq!(sink.write(b"hello").unwrap(), 0);
    sink.flush().unwrap();
}
"""
    rust = f"pub mod model {{\n{to_rust(source)}\n}}\n{host}"
    binary = build("methods", {"caller": rust})["caller"]
    subprocess.run([binary], check=True)


def test_an_error_copy_keeps_the_same_cause(tmp_path: Path):
    """Cloning an error retains its original source, even when that source cannot be cloned."""
    source = tmp_path / "low.crn"
    source.write_text(
        "class Low(Exception):\n    level: int\n\n\n"
        "def read(path: str) -> str raise Low:\n    try:\n        return read_text(path)\n"
        "    except IoError as error:\n        raise Low(3) from error\n",
        encoding="utf-8",
    )
    host = """
use std::error::Error;
fn main() {
    let error = low::read("no such file").unwrap_err();
    let said = error.source().unwrap().to_string();
    let copied = error.clone();
    assert!(std::ptr::eq(error.source().unwrap(), copied.source().unwrap()));
    drop(error);
    assert_eq!(copied.level, 3);
    assert!(!said.is_empty());
    assert_eq!(copied.source().unwrap().to_string(), said);
}
"""
    rust = f"pub mod low {{\n{to_rust(source)}\n}}\n{host}"
    binary = build("causes", {"caller": rust})["caller"]
    subprocess.run([binary], check=True)


def test_an_import_keeps_the_names_from_its_file(tmp_path: Path):
    """A caller imports a class under a new name alongside a local class of the original name."""
    model = "class Player:\n    hp: int\n\n\nclass PlayerRef:\n    hp: int\n"
    caller = """from .model import Player as Guest, PlayerRef as Owner


class Player:
    guest: Guest


def main():
    print(Player(Guest(3)).guest.hp, Owner(4).hp)
"""
    (tmp_path / "model.crn").write_text(model, encoding="utf-8")
    (tmp_path / "main.crn").write_text(caller, encoding="utf-8")
    ran = subprocess.run(
        [sys.executable, "-m", "carnelian", "run", "main.crn"],
        cwd=tmp_path,
        capture_output=True,
        encoding="utf-8",
        env={**os.environ, "RUSTFLAGS": "-Dwarnings"},
    )
    assert (ran.returncode, ran.stdout, ran.stderr) == (0, "3 4\n", "")
