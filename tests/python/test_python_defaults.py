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
