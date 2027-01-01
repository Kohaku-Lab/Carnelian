"""The work type is the same before and after giving an operand a name."""

import ast
import struct
from pathlib import Path

import pytest
from test_numeric_defaults import cli


@pytest.mark.parametrize("width", ["i32", "bigint", "f32"])
@pytest.mark.parametrize("wide", [False, True])
def test_working_width(tmp_path: Path, width: str, wide: bool):
    """Four routes to each of seven operations, checked against independent numeric values."""
    floating = width == "f32"
    option = "--float" if floating else "--int"
    if floating:
        ty = "f64" if wide else "float"
        value = 16777217.0 if wide else 16777216.0
    else:
        ty = "i64" if wide else "int"
        value = 3000000000 if wide else 46339 if width == "i32" else 10**40

    source = tmp_path / "main.crn"
    lines = [
        f"def identity(n: {ty}) -> {ty}:",
        "    return n",
        "",
        "",
        "def main():",
        f"    x: {ty} = {value:.1f}" if floating else f"    x: {ty} = {value}",
        "    y = x + 0",
        f"    items: list[{ty}] = [x]",
    ]
    for operand in ("(x + 0)", "y", "identity(x)", "items[0]"):
        lines.extend(
            [
                f"    print({operand} + 1)",
                f"    print(-{operand})",
                f"    print(abs({operand}))",
                f"    print(sum([{operand}], 1))",
                f"    print(round({operand}, 0))",
                f"    print(divmod({operand}, 2))",
                f"    print(pow({operand}, 2))",
            ]
        )
    source.write_text("\n".join(lines) + "\n", encoding="utf-8")
    run = cli(source, "run", option, width)
    assert run.returncode == 0, run.stderr
    actual = [ast.literal_eval(line) for line in run.stdout.splitlines()]

    def work(number):
        if floating and not wide:
            return struct.unpack("f", struct.pack("f", number))[0]
        return number

    expected = [
        work(value + 1),
        -value,
        abs(value),
        work(value + 1),
        round(value, 0),
        divmod(value, 2),
        work(pow(value, 2)),
    ]
    assert actual == expected * 4


@pytest.mark.parametrize(
    "expression", ["sum([n, n, -n])", "sum([n, -n], n)", "sum(x for x in [n, n, -n])"]
)
def test_each_integer_addition_is_checked(tmp_path: Path, expression: str):
    source = tmp_path / "main.crn"
    source.write_text(f"def main():\n    n = 2000000000\n    print({expression})\n")
    run = cli(source, "run", "--int", "i32")
    assert run.returncode != 0
    assert "main.crn:3" in run.stderr and "does not fit" in run.stderr, run.stderr


def test_sum_and_round_do_not_use_machine_width(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""def main():
    print(sum([16777216.0, 1.0, -16777216.0]))
    print(sum([1.0, -16777216.0], 16777216.0))
    xs: list[f64] = [16777216.0, 1.0, -16777216.0]
    print(sum(xs))
    large: f64 = 1e30
    print(round(large), round(-large), round(2.5), round(3.5))
""")
    run = cli(source, "run", "--int", "bigint", "--float", "f32")
    assert run.returncode == 0, run.stderr
    assert run.stdout.splitlines() == ["0.0", "0.0", "1.0", f"{round(1e30)} {round(-1e30)} 2 4"]


@pytest.mark.parametrize("width", ["i32", "bigint", "i64"])
def test_zero_step_is_rejected_during_check(tmp_path: Path, width: str):
    source = tmp_path / "main.crn"
    source.write_text("def main():\n    print(list(range(0, 10, 0)))\n")
    check = cli(source, "check", "--int", width)
    assert check.returncode != 0
    assert "with steps of 0" in check.stderr


def test_wide_library_result_remains_wide(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""from std.math import sqrt


def main():
    x: f64 = 16777216.0 * 16777216.0
    r = sqrt(x)
    c = r + 1.0
    print(c - r)
""")
    run = cli(source, "run", "--float", "f32")
    assert run.returncode == 0, run.stderr
    assert run.stdout == "1.0\n"


def test_wide_value_in_a_narrow_project(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("def wrong(x: i64) -> int:\n    return x\n")
    check = cli(source, "check", "--int", "i32")
    assert check.returncode != 0
    assert "the function gives int, and this is i64" in check.stderr
