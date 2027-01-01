"""An object's length is checked when the language asks for it."""

from pathlib import Path

import pytest
from test_numeric_defaults import cli

SIZED = """class Size:
    n: int

    def __len__(self) -> int:
        print("asked")
        return self.n


"""


@pytest.mark.parametrize("width", ["i64", "i32", "bigint"])
@pytest.mark.parametrize("ask", ["print(len(x))", "if x:\n        print(1)", "print(bool(x))"])
def test_negative_length(tmp_path: Path, width: str, ask: str):
    source = tmp_path / "main.crn"
    source.write_text(SIZED + f"def main():\n    x = Size(-1)\n    {ask}\n")
    run = cli(source, "run", "--int", width)
    assert run.returncode != 0
    assert run.stdout == "asked\n", run.stderr
    assert "__len__() returned a negative length" in run.stderr
    assert "main.crn:11" in run.stderr


def test_explicit_call_and_truth_precedence(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text(SIZED + """class Truth:
    n: int

    def __bool__(self) -> bool:
        return True

    def __len__(self) -> int:
        return -1


def main():
    x = Size(-2)
    print(x.__len__())
    print(bool(Truth(1)))
    print(len(Size(0)), bool(Size(0)), bool(Size(2)))
""")
    run = cli(source, "run")
    assert run.returncode == 0, run.stderr
    assert run.stdout == "asked\n-2\nTrue\nasked\nasked\nasked\n0 False True\n"


@pytest.mark.parametrize("width", ["i64", "i32", "bigint"])
def test_tuple_and_range_are_evaluated_once(tmp_path: Path, width: str):
    source = tmp_path / "main.crn"
    source.write_text("""def mark(n: int) -> int:
    print(n)
    return n


def main():
    t = ("hello", True)
    print(len(t), len((mark(1), mark(2), "x")), t[0])
    print(len(range(mark(8), mark(1), mark(-2))))
    print(len(range(10)), len(range(-1)), len(range(4, 4)), len(range(1, 4, -1)))
    print(len(range(-10, 6, 3)), len(range(1, -10, -3)), len(range(1, 2, 50)))
""")
    run = cli(source, "run", "--int", width)
    assert run.returncode == 0, run.stderr
    assert run.stdout == "1\n2\n2 3 hello\n8\n1\n-2\n4\n10 0 0 0\n6 4 1\n"


@pytest.mark.parametrize("bits", [32, 64])
def test_range_difference_and_step_are_wider_than_length(tmp_path: Path, bits: int):
    source = tmp_path / "main.crn"
    low = -(1 << (bits - 1))
    high = -low - 1
    source.write_text(f"""def main():
    print(len(range({low}, {high}, {high})))
    print(len(range({high}, {low}, {low})))
    print(len(range({low}, {high})))
""")
    run = cli(source, "run", "--int", f"i{bits}")
    assert run.returncode != 0
    assert run.stdout == "3\n2\n", run.stderr
    assert "main.crn:4" in run.stderr and "does not fit" in run.stderr


def test_large_range_and_variable_zero_step(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""def main():
    big = 10 ** 100
    print(len(range(-big, big, 3)), len(range(big, -big, -3)))
    step = 0
    print(len(range(3, 3, step)))
""")
    run = cli(source, "run", "--int", "bigint")
    expected = (2 * 10**100 + 2) // 3
    assert run.returncode != 0
    assert run.stdout == f"{expected} {expected}\n", run.stderr
    assert "main.crn:5" in run.stderr and "zero" in run.stderr


def test_rust_method_is_suggested_only_when_found(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""from rust.std.collections import VecDeque
from rust.std.path import PathBuf


def main():
    q: VecDeque[int] = VecDeque.new()
    p = PathBuf.new()
    print(len(q))
    print(len(p))
""")
    result = cli(source, "check")
    assert result.returncode != 0
    assert "q.len()" in result.stderr and "p.len()" not in result.stderr, result.stderr
