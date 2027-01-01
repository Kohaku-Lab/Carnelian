"""What a class of another file says in `__repr__`."""

from pathlib import Path

from test_run import run

PARTS = """class Part:
    size: int

    def __repr__(self) -> str:
        return f"Part<{self.size}>"
"""

MAIN = """from .parts import Part


class Box:
    part: own Part


def lent(part: view Part) -> str:
    return repr(part) + f"{part!r}"


def main():
    print(Box(Part(1)), repr(Part(2)), lent(Part(3)), [Part(4)])
"""


ENUM = """enum Kind:
    One
    Two(size: int)

    def __repr__(self) -> str:
        return "a kind"


def main():
    print(repr(Kind.One), f"{Kind.Two(1)!r}", [Kind.One])
"""


def test_a_class_of_another_file_says_it_where_it_stands(tmp_path: Path):
    """A field that owns it, a loan and an object without a name."""
    (tmp_path / "parts.crn").write_text(PARTS, encoding="utf-8")
    code, said, wrong = run(tmp_path, MAIN)
    assert code == 0, wrong
    assert said == "Box(part=Part<1>) Part<2> Part<3>Part<3> [Part<4>]\n"


def test_an_enum_says_it(tmp_path: Path):
    """One value, a value in a text and one in a list."""
    code, said, wrong = run(tmp_path, ENUM)
    assert code == 0, wrong
    assert said == "a kind a kind [a kind]\n"
