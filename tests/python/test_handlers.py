"""Ordinary `or` tests truth. Error handlers act on failures and missing values."""

from pathlib import Path

import pytest
from test_examples import carnelian

LOOKUP = """class Missing(Exception):
    pass


def lookup(n: int) -> int | None raise Missing:
    print("lookup", n)
    if n < 0:
        raise Missing("failed")
    if n == 0:
        return None
    return 0
"""


def test_one_layer_at_a_time(tmp_path: Path):
    """Zero, False and empty values survive; a single handler leaves a successful None intact."""
    program = LOOKUP + """

def require(n: int) -> int raise Missing:
    return lookup(n) or raise or raise Missing("absent")


def main():
    print({"a": 0}.get("a") or stop)
    print({"a": False}.get("a") or stop)
    print(repr({"a": ""}.get("a") or stop))
    rows: dict[str, list[int]] = {"a": []}
    print(rows.get("a") or stop)
    print(lookup(0) or stop)
    print((int("0") or stop) or 5)
    for ok in [True, False]:
        print(int("9") if ok else 1 or stop)
    for n in [1, 0, -1]:
        try:
            print(require(n))
        except Missing as error:
            print(error)
"""
    (tmp_path / "shop.crn").write_text(program, encoding="utf-8")
    ran = carnelian("run", "shop.crn", folder=tmp_path)
    assert ran.returncode == 0, ran.stderr
    assert ran.stdout == (
        "0\nFalse\n''\n[]\nlookup 0\nNone\n5\n9\n1\n"
        "lookup 1\n0\nlookup 0\nabsent\nlookup -1\nfailed\n"
    )


@pytest.mark.parametrize(
    ("text", "hint"),
    [
        ('name or raise Missing("empty")', 'if not name:\n    raise Missing("empty")'),
        ('n > 0 or raise Missing("bad")', 'if not n > 0:\n    raise Missing("bad")'),
        ("name or stop", "assert name"),
        ('{"a": 1}.get("a") or raise', "or raise Missing("),
        ("lookup(n) or raise", "(lookup(n) or raise) or raise Missing("),
        ("int(name) or stop or 5", "(int(name) or stop) or 5"),
    ],
)
def test_invalid_handler(tmp_path: Path, text: str, hint: str):
    """The diagnostic gives the intended test or the grouping that makes it explicit."""
    code = LOOKUP + f"\n\ndef read(name: str, n: int) -> int raise Missing:\n    return {text}\n"
    (tmp_path / "bad.crn").write_text(code, encoding="utf-8")
    wrong = carnelian("check", "bad.crn", folder=tmp_path)
    assert wrong.returncode == 1, wrong.stderr
    assert hint in wrong.stderr
