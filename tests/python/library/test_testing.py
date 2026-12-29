"""Failure diagnostics and edge cases for ``std.testing``."""

from pathlib import Path

from programs import run

FAILURES = [
    ("assert_eq(1, 2)", "expected 2, got 1"),
    ('assert_eq(1, 2, message="custom")', "expected 2, got 1: custom"),
    ("assert_ne(1, 1)", "did not expect 1, got 1"),
    ('assert_ne(1, 1, message="custom")', "did not expect 1, got 1: custom"),
    ("assert_close(1.0, 2.0)", "expected 2.0, got 1.0 (rel_tol=1e-09, abs_tol=0.0)"),
    (
        'assert_close(1.0, 2.0, message="custom")',
        "expected 2.0, got 1.0 (rel_tol=1e-09, abs_tol=0.0): custom",
    ),
    ("assert_contains([1], 2)", "expected [1] to contain 2"),
    ('assert_contains([1], 2, message="custom")', "expected [1] to contain 2: custom"),
    ("assert_contains_text('red', 'blue')", "expected red to contain blue"),
    (
        'assert_contains_text("red", "blue", message="custom")',
        "expected red to contain blue: custom",
    ),
    ("assert_none(1)", "expected None, got 1"),
    ('assert_none(1, message="custom")', "expected None, got 1: custom"),
    ("assert_some(missing)", "expected Some value, got None"),
    ('assert_some(missing, message="custom")', "expected Some value, got None: custom"),
    ("assert_true(False)", "expected True, got False"),
    ('assert_true(False, message="custom")', "expected True, got False: custom"),
    ("assert_false(True)", "expected False, got True"),
    ('assert_false(True, message="custom")', "expected False, got True: custom"),
    ("fail()", "test failed"),
    ('fail("")', "test failed"),
    ('fail("custom")', "custom"),
    ("assert_close(nan(), nan())", "expected nan, got nan"),
    ("assert_close(nan(), 1.0)", "expected 1.0, got nan"),
    ("assert_close(infinity(), -infinity())", "expected -inf, got inf"),
    ("assert_close(1.0, 2.0, rel_tol=-1.0)", "a tolerance is never negative"),
    ("assert_close(1.0, 2.0, abs_tol=-1.0)", "a tolerance is never negative"),
]


PROGRAM = """
from std.env import var
from std.math import infinity, nan
from std.testing import assert_close, assert_contains, assert_contains_text, assert_eq
from std.testing import assert_false, assert_ne, assert_none, assert_some, assert_true, fail


def main():
    missing: int | None = None
    match int(var("CASE") or "") or stop:
CASES
        case _:
            print("begin")
"""


def test_testing_failures_use_one_case_dispatched_program(folder: Path):
    """Every testing assertion reports values, messages, and edge-case failures."""
    cases = [f"        case {at}:\n            {call}" for at, (call, _) in enumerate(FAILURES)]
    program = folder / "testing_failures.crn"
    program.write_text(PROGRAM.replace("CASES", "\n".join(cases)).lstrip(), encoding="utf-8")

    assert run(program, CASE="99")[:2] == (0, "begin\n")
    for at, (call, wanted) in enumerate(FAILURES):
        code, said, why = run(program, CASE=str(at))
        assert code != 0 and said == "", call
        assert wanted in why and "panicked" not in why, f"{call}: {why}"
