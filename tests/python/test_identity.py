"""Both sides of `is` can produce a handle or borrow one, including through a generic lookup."""

import contextlib
import io
import subprocess
import sys
from itertools import product

import pytest
from as_python import as_python
from crates import build, to_rust

CASES = {
    "Node": "Node(None)",
    "list[int]": "[1]",
    "dict[str, int]": '{"a": 1}',
    "set[int]": "{1}",
}


def comparisons(ty):
    """Only a class can also be the receiver of a method."""
    sources = [
        "a",
        "self.a",
        "xs[0]",
        "xs[-1]",
        'd["k"]',
        "t[0]",
        "links[0].next",
        "fresh()",
        "item",
    ]
    if ty == "Node":
        sources.append("self")
    return [f"{a} {op} {b}" for a, b, op in product(sources, sources, ("is", "is not"))]


def program(ty, expressions):
    """One alias, one equal but distinct object, and a fresh result on each call."""
    owner, field = ("Node", "Node | None") if ty == "Node" else ("Holder", ty)
    questions = "\n".join(f"            print({expr})" for expr in expressions)
    return f"""class Link:
    next: {ty}


class {owner}:
    a: {field}

    def ask(self, a: {ty}):
        other = fresh()
        xs = [a, other]
        d = {{"k": a}}
        t = (other, 1)
        links = [Link(a)]
        for item in xs:
{questions}


def fresh() -> {ty}:
    return {CASES[ty]}


def main():
    a = fresh()
    holder = {owner}(a)
    holder.ask(a)
"""


@pytest.mark.parametrize("ty", CASES)
def test_identity_sources(ty, tmp_path):
    expressions = comparisons(ty)
    text = program(ty, expressions)
    source = tmp_path / "main.crn"
    source.write_text(text, encoding="utf-8")
    rust = to_rust(source)
    binary = build("identity", {"sources": rust})["sources"]
    result = subprocess.run([binary], capture_output=True, encoding="utf-8", check=True)
    expected = io.StringIO()
    with contextlib.redirect_stdout(expected):
        as_python(text).main()
    for expr, rust, python in zip(
        expressions * 2, result.stdout.splitlines(), expected.getvalue().splitlines(), strict=True
    ):
        assert rust == python, expr


def refused(source, text, marker):
    source.write_text(text, encoding="utf-8")
    check = [sys.executable, "-m", "carnelian", "check", str(source)]
    ran = subprocess.run(check, capture_output=True, encoding="utf-8")
    assert ran.returncode != 0
    for hint in (f"leave out `{marker}`", "compare the contents", "=="):
        assert hint in ran.stderr, ran.stderr


@pytest.mark.parametrize("ty", CASES)
@pytest.mark.parametrize(
    "marker,source",
    [
        ("view", "def ask(x: view T) -> bool:\n    return x is x"),
        ("own", "def ask(x: own T) -> bool:\n    return x is x"),
        ("own", "def ask(x: own T | None) -> bool:\n    return x is not x"),
        (
            "own",
            "class Box:\n    x: own T\n\n    def ask(self) -> bool:\n"
            "        return self.x is self.x",
        ),
        ("own", "def ask(xs: list[own T]) -> bool:\n    x = xs[0]\n    return x is xs[-1]"),
        ("own", 'def ask(d: dict[str, own T | None]) -> bool:\n    return d["a"] is d["b"]'),
    ],
)
def test_unshared_sources(tmp_path, ty, marker, source):
    text = "class Node:\n    n: int\n\n\n" + source.replace("T", ty) + "\n"
    refused(tmp_path / "main.crn", text, marker)


@pytest.mark.parametrize(
    "call", ["x.same(y)", "y.same(x)", "via(x, y)", "via(y, x)", "via(alias, y)"]
)
@pytest.mark.parametrize("origin", ["x: own Node", "xs: list[own Node]", "x: view Node"])
def test_identity_through_calls(tmp_path, origin, call):
    bind = "x = xs[0]\n    " if origin.startswith("xs:") else ""
    text = f"""class Node:
    n: int

    def same(self, other: Node) -> bool:
        return self is other


def via(a: Node, b: Node) -> bool:
    return a.same(b)


def test({origin}, y: Node) -> bool:
    {bind}alias = x
    return {call}
"""
    refused(tmp_path / "main.crn", text, "view" if "view" in origin else "own")
