"""Properties are fresh read-only method calls on either side of the Python boundary."""

import ast
import os
import subprocess
import sys
from pathlib import Path

import pytest
from crates import build_extension

CLI = Path(sys.executable).with_name("carnelian.exe" if os.name == "nt" else "carnelian")


SOURCE = """class Rect:
    width: int
    height: int

    @property
    def area(self) -> int:
        return self.width * self.height

    @property
    def label(self) -> str:
        return f"{self.area} units"
"""


def command(tmp_path, code, mode="check"):
    path = tmp_path / "geometry.crn"
    path.write_text(code, encoding="utf-8")
    return subprocess.run([CLI, mode, path], text=True, capture_output=True, encoding="utf-8")


def test_exported_getter_and_stub(tmp_path):
    code = "export Rect to python\n\n\n" + SOURCE
    built = command(tmp_path, code, "build")
    assert built.returncode == 0, built.stderr
    module = build_extension("geometry_properties", built.stdout)
    rect = module.Rect(2, 3)
    assert rect.area == 6
    rect.width = 5
    assert rect.area == 15
    assert rect.label == "15 units"
    with pytest.raises(AttributeError):
        rect.area = 1

    stub = command(tmp_path, code, "stubs")
    assert stub.returncode == 0, stub.stderr
    methods = {
        n.name: n for n in ast.walk(ast.parse(stub.stdout)) if isinstance(n, ast.FunctionDef)
    }
    for name, ty in [("area", "int"), ("label", "str")]:
        method = methods[name]
        assert [ast.unparse(d) for d in method.decorator_list] == ["property"]
        assert ast.unparse(method.returns) == ty


@pytest.mark.parametrize(
    "use, message",
    [
        ("print(p.area())", "remove the parentheses"),
        ("p.area = 3", "read-only property"),
        ("p.area += 1", "read-only property"),
        ("p.values.append(2)", "read-only property"),
        ("p.values[0] = 1", "read-only property"),
        ("change(p.values)", "read-only property"),
        ("if p.maybe is not None:\n        print(p.maybe + 1)", "None"),
    ],
)
def test_not_a_place(tmp_path, use, message):
    code = SOURCE + """
    @property
    def values(self) -> list[int]:
        return [self.width]

    @property
    def maybe(self) -> int | None:
        return self.width


def change(mutable numbers: list[int]):
    numbers.append(3)


def test(mutable p: Rect):
    """ + use + "\n"
    failed = command(tmp_path, code)
    assert failed.returncode == 1 and message in failed.stderr, failed.stderr
    if "p.area()" in use:
        assert "remove the parentheses: p.area" in failed.stderr


@pytest.mark.parametrize(
    "body",
    [
        "def x(mutable self) -> int:\n        return 2",
        "def x(self, n: int) -> int:\n        return n",
        "def x(self) -> int raise IoError:\n        return 2",
        'def x(self) -> int:\n        raise IoError("bad")',
        "def x(self) -> int:\n        return await self.y",
        "async def x(self) -> int:\n        return 2",
        "def x(self) -> yield int:\n        yield 2",
    ],
)
def test_invalid_property_suggests_regular_method(tmp_path, body):
    code = "class Bad:\n    y: int\n\n    @property\n    " + body + "\n"
    failed = command(tmp_path, code)
    assert failed.returncode == 1 and "regular method" in failed.stderr, failed.stderr


@pytest.mark.parametrize(
    "change",
    [
        "self.cache = 3",
        "self.cache += 1",
        "self.rows.append(3)",
        "alias = self.rows\n        alias.append(3)",
    ],
)
def test_property_preserves_the_callers_data(tmp_path, change):
    code = f"""class Scores:
    cache: int
    rows: list[int]

    @property
    def total(self) -> int:
        {change}
        return self.cache
"""
    failed = command(tmp_path, code)
    assert failed.returncode == 1 and "caller" in failed.stderr, failed.stderr
