"""Values that Python leaves out where it makes an object or an error."""

from pathlib import Path

import pytest
from test_causes import used
from test_family_files import write

KINDS = """type Size = int | str

LIMIT = 7


enum Color:
    Red
    Mixed(part: int | str)


class Item:
    n: int
    tags: list[str] = []


"""
FIELDS = """    union: int | str = 5
    named: Size = "big"
    maybe_union: int | str | None = 6
    maybe: int | None = 8
    nothing: int | str | None = None
    color: Color = Color.Red
    mixed: Color = Color.Mixed(3)
    numbers: list[int] = [1, 2]
    unions: list[int | str] = [1, "a"]
    empty: list[int | str] = []
    item: Item = Item(4)
    constant: int = LIMIT
    half: float = 2
    small: u8 = 5
    below: i32 = -3
    short: f32 = 0.5
    large: bigint = 6
"""
SHOWN = """[
    one.union,
    one.named,
    one.maybe_union,
    one.maybe,
    one.nothing,
    one.color == defaults.Color.Red,
    one.mixed == defaults.Color.Mixed(3),
    list(one.numbers),
    list(one.unions),
    list(one.empty),
    one.item.n,
    one.constant,
    one.half,
    one.small,
    one.below,
    one.short,
    one.large,
]"""
EXPECTED = [5, "big", 6, 8, None, True, True, [1, 2], [1, "a"], [], 4, 7, 2.0, 5, -3, 0.5, 6]


@pytest.mark.parametrize("plain", ["", "all"], ids=["tidy", "plain"])
@pytest.mark.parametrize("head", ["class Made:", "class Made(Exception):"], ids=["class", "error"])
def test_what_is_left_out_has_its_default(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, head: str, plain: str
):
    """A class and an error take the same."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    source = f"export Color, Item, Made, take to python\n\n{KINDS}{head}\n{FIELDS}\n\n"
    source += "def take(one: int | str = 9) -> int | str:\n    return one\n"
    write(tmp_path, {"defaults": source})
    use = "import carnelian\n\ncarnelian.allow_imports()\nimport defaults\n\n"
    use += (
        f"one = defaults.Made()\nprint({SHOWN})\nprint(defaults.take(), defaults.Made('x').union)\n"
    )
    assert used(tmp_path, use) == [str(EXPECTED), "9 x"]


SETTINGS = """[package]
name = "numbers"
version = "0.1.0"
edition = "2021"

[package.metadata.carnelian]
"""
NUMBERS = """export Made, Bad, half to python


class Made:
FIELDS

class Bad(Exception):
FIELDS

def half(n: int = 5, x: float = 0.5) -> float:
    return x + float(n)
""".replace(
    "FIELDS",
    """    whole: int = 5
    maybe: int | None = -8
    part: float = 0.5
    even: float = 2
    maybe_part: float | None = 2
    listed: list[int] = []
    named: dict[str, int] = {}
""",
)
USE_NUMBERS = """import carnelian

carnelian.allow_imports()
import numbers_here as here

for one in here.Made(), here.Bad():
    print(one.whole, one.maybe, one.part, one.even, one.maybe_part, one.listed, one.named)
print(here.half())
"""


@pytest.mark.parametrize("plain", ["", "all"], ids=["tidy", "plain"])
@pytest.mark.parametrize("setting", ['int = "i32"', 'int = "bigint"', 'float = "f32"'])
def test_defaults_are_numbers_of_the_project(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, setting: str, plain: str
):
    """The project says how wide `int` and `float` are."""
    monkeypatch.setenv("RUSTFLAGS", "-Dwarnings")
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    write(tmp_path, {"numbers_here": NUMBERS})
    (tmp_path / "Cargo.toml").write_text(f"{SETTINGS}{setting}\n", encoding="utf-8")
    made = "5 -8 0.5 2.0 2.0 [] {}"
    assert used(tmp_path, USE_NUMBERS) == [made, made, "5.5"]
