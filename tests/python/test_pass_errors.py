"""An explicit or raise forwards only what the enclosing handlers leave unmatched."""

from pathlib import Path

import pytest
from crates import build_extension, to_rust
from test_run import run
from test_serve import Editor, editor, repaired  # noqa: F401

PAIR = """class A(Exception):
    pass


class B(Exception):
    pass


def work(n: int) -> int raise A, B:
    if n == 1:
        raise A("a")
    if n == 2:
        raise B("b")
    return n


"""

OUTER = """def outer(n: int) raise B:
    try:
        work(n) or raise
    except A as error:
        print("caught", error)


"""

MAIN = """def main():
    for n in range(3):
        try:
            outer(n)
        except B as error:
            print("outside", error)
"""


def test_partial_repair(editor: Editor):  # noqa: F811
    """The suggested edit applies to the call, not its return statement."""
    implicit = PAIR + OUTER.replace(" or raise", "") + MAIN
    fixed, preferred = repaired(editor, implicit)["pass the other on"]
    assert preferred and fixed == PAIR + OUTER + MAIN


def test_missing_declaration(tmp_path: Path):
    """Only the uncaught type needs to appear in the first line."""
    code = PAIR + OUTER.replace(" raise B:", ":")
    status, _, notes = run(tmp_path, code)
    assert status and "`B` goes to the caller" in notes and "first line: raise B" in notes
    assert "`A` goes" not in notes


@pytest.mark.parametrize("declared", ["raise B", "raise", "raise Exception"])
def test_partial_call(tmp_path: Path, declared: str):
    """A closed or open result keeps the original message when it leaves the inner try."""
    code = PAIR + OUTER.replace("raise B:", declared + ":")
    code += MAIN.replace("except B as", "except Exception as")
    assert run(tmp_path, code) == (0, "caught a\noutside b\n", "")


def test_nested_cleanup(tmp_path: Path):
    """A loop inside a protected region leaves by the right finally before the outer catch."""
    code = PAIR + """def main():
    for n in range(3):
        try:
            try:
                print(work(n) or raise)
            except A as e:
                print(e)
            else:
                print("success")
            finally:
                print("close", n)
        except B as e:
            print(e)
"""
    assert run(tmp_path, code) == (0, "0\nsuccess\nclose 0\na\nclose 1\nclose 2\nb\n", "")


def test_comprehension(tmp_path: Path):
    """The exit belongs to the expression that failed inside the comprehension."""
    body = OUTER.replace("work(n) or raise", "print([work(i) or raise for i in [n]])")
    assert run(tmp_path, PAIR + body + MAIN) == (0, "[0]\ncaught a\noutside b\n", "")


def test_async(tmp_path: Path):
    """An awaited call has the same rule as an immediate one."""
    body = PAIR + OUTER + MAIN
    body = body.replace("def ", "async def ").replace("work(n) or", "await work(n) or")
    body = body.replace("            outer(n)", "            await outer(n)")
    assert run(tmp_path, body) == (0, "caught a\noutside b\n", "")


def test_parent_and_siblings(tmp_path: Path):
    """Two handled alternatives and one escaping child go to different destinations."""
    code = PAIR.replace("class A", "class Parent(Exception):\n    pass\n\n\nclass A")
    code = code.replace("class A(Exception)", "class A(Parent)")
    code = code.replace("raise A, B:", "raise A, B, ValueError:")
    code = code.replace("    return n", '    raise ValueError("other")')
    code += OUTER.replace("except A", "except (Parent, ValueError)") + MAIN
    assert run(tmp_path, code) == (0, "caught other\ncaught a\noutside b\n", "")


def test_open_carrier(tmp_path: Path):
    """A concrete catch can pass the remaining open carrier through unchanged."""
    code = PAIR.replace("raise A, B:", "raise:") + OUTER.replace(" raise B:", " raise:")
    code += MAIN.replace("except B as", "except Exception as")
    assert run(tmp_path, code) == (0, "caught a\noutside b\n", "")


def test_cleanup_with(tmp_path: Path):
    """The open resource is closed before either handler sees the error."""
    gate = """class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None):
        print("closing", failed)


"""
    body = OUTER.replace("        work(n)", "        with Gate():\n            work(n)")
    expected = "closing False\nclosing True\ncaught a\nclosing True\noutside b\n"
    assert run(tmp_path, PAIR + gate + body + MAIN) == (0, expected, "")


def test_history(tmp_path: Path):
    """Forwarded exceptions preserve both explicit causes and implicit context in Python."""
    source = tmp_path / "partial_history.crn"
    program = """export A, B, work, outer to python


class Gate:
    def __enter__(self) -> Gate:
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None) raise B:
        raise B("second")


""" + PAIR.replace('raise B("b")', 'raise B("b") from A("first")')
    program = program.replace(
        "    return n",
        """    with Gate():
        raise A("previous")""",
    )
    source.write_text(program + OUTER, encoding="utf-8")
    ext = build_extension("partial_history", to_rust(source))
    for call in (ext.work, ext.outer):
        with pytest.raises(ext.B, match="b") as explicit:
            call(2)
        assert isinstance(explicit.value.__cause__, ext.A)
        assert str(explicit.value.__cause__) == "first"
        with pytest.raises(ext.B, match="second") as implicit:
            call(0)
        assert implicit.value.__cause__ is None
        assert isinstance(implicit.value.__context__, ext.A)
        assert str(implicit.value.__context__) == "previous"


def test_replacement(tmp_path: Path):
    """An enclosing handler sees the replacement rather than the original alternatives."""
    code = PAIR + OUTER.replace(" or raise", ' or raise A("changed")') + MAIN
    assert run(tmp_path, code) == (0, "caught changed\ncaught changed\n", "")
