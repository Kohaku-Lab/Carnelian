"""Numeric defaults belong to the project, not to the working directory or a cache entry."""

import json
import subprocess
import sys
from pathlib import Path

import pytest
from test_importing import said

PROGRAM = """def total(xs: list[int]) -> int:
    return sum(xs)


def difference(x: float) -> float:
    return (x + 1.0) - x


def main():
    xs = [i * 2 for i in range(1, 6, 2)]
    print(total(xs), len(xs), xs[-1], list(reversed(range(3))))
    print(list(enumerate(xs, 2)))
    print(difference(16777216.0), 5 / 2, 2 ** 8, 3 << 1)
    print(7 // -2, 7 % -2, divmod(-7, 2), round(2.5))
    print(bytes([65, 66])[1], list(b"ab"), chr(65), ord("B"))
    a: int = int("23") or stop
    b: int = int("ff", 16) or stop
    c: float = float("1.5") or stop
    print(a, b, c)
"""


def cli(source: Path, action: str, *flags: str, after=()):
    """Invoke the current interpreter even when there is no console script next to it."""
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", action, *flags, str(source), *after],
        capture_output=True,
        encoding="utf-8",
        check=False,
    )
    assert "this is a bug in Carnelian" not in result.stderr + result.stdout, result.stderr
    return result


@pytest.mark.parametrize("integer", ["i64", "i32", "bigint"])
@pytest.mark.parametrize("floating,delta", [("f64", "1.0"), ("f32", "0.0")])
def test_calculations(tmp_path: Path, integer: str, floating: str, delta: str):
    source = tmp_path / "main.crn"
    source.write_text(PROGRAM, encoding="utf-8")
    run = cli(source, "run", "--int", integer, "--float", floating)
    assert run.returncode == 0, run.stderr
    assert run.stdout.splitlines() == [
        "18 3 10 [2, 1, 0]",
        "[(2, 2), (3, 6), (4, 10)]",
        f"{delta} 2.5 256 6",
        "-4 -1 (-4, 1) 2",
        "66 [97, 98] A 66",
        "23 255 1.5",
    ]


def test_nearest_manifest_and_overrides(tmp_path: Path):
    (tmp_path / "Cargo.toml").write_text('package.metadata.carnelian.int = "i32"\n')
    inner = tmp_path / "nested"
    inner.mkdir()
    source = inner / "main.crn"
    source.write_text("def main():\n    n: int = 2147483648\n    print(n)\n")
    assert cli(source, "check").returncode != 0
    manifest = inner / "Cargo.toml"
    manifest.write_text('''[package]
description = """
[package.metadata.carnelian]
int = 'i32'
"""
# metadata.carnelian.int = 'i32'
''')
    checked = cli(source, "check")
    assert checked.returncode == 0, checked.stderr
    manifest.write_text('package.metadata.carnelian = { int = "i32", float = "f32" }\n')
    run = cli(source, "run", "--int", "bigint", after=("--int", "i32"))
    assert run.returncode == 0, run.stderr
    assert run.stdout == "2147483648\n"
    assert "int=bigint, float=f32" in run.stderr


@pytest.mark.parametrize(
    "bad,detail",
    [
        ('int = "u64"', "bigint"),
        ('float = "f16"', "f64"),
        ("int = 32", "string"),
        ('flot = "f32"', "unknown setting"),
        ("int = ]", "error"),
    ],
)
def test_bad_manifest_points_to_manifest(tmp_path: Path, bad: str, detail: str):
    (tmp_path / "Cargo.toml").write_text(f"[package.metadata.carnelian]\n# choices\n{bad}\n")
    source = tmp_path / "main.crn"
    source.write_text("def main():\n    print(1)\n")
    result = cli(source, "check")
    assert result.returncode != 0
    assert "Cargo.toml:3" in result.stderr, result.stderr
    assert detail in result.stderr, result.stderr


@pytest.mark.parametrize("action", ["check", "run", "build", "explain", "steps", "stubs"])
def test_unknown_width_keeps_independent_diagnostics(tmp_path: Path, action: str):
    """A broken manifest is reported once alongside independent source diagnostics."""
    (tmp_path / "Cargo.toml").write_text("[dependencies\n")
    source = tmp_path / "main.crn"
    source.write_text("""from rust.strsim import levenshtein
from rust.either import Either


def main():
    print(levenshtein("a", "b"), typo)
    bad: str = 42
    print(bad)
""")
    result = cli(source, action)
    assert result.returncode == 1, result
    if action in ("build", "run"):
        assert not result.stdout
    assert result.stderr.count("Cargo.toml:") == 1, result.stderr
    assert result.stderr.count("main.crn:") == 2, result.stderr
    assert "main.crn:6:" in result.stderr and "typo" in result.stderr
    assert "main.crn:7:" in result.stderr and "str" in result.stderr


@pytest.mark.parametrize(
    "program",
    [
        'from rust.strsim import levenshtein\n\ndef main():\n    print(levenshtein("a", "b"))\n',
        "from rust.crate import helper\n\ndef main():\n    x = helper()\n    print(x)\n",
    ],
)
def test_unavailable_crate_in_complete_file(tmp_path: Path, program: str):
    """Skip the incomplete body but still check ownership in a separate function."""
    (tmp_path / "Cargo.toml").write_text("[dependencies\n")
    source = tmp_path / "main.crn"
    source.write_text(program)
    result = cli(source, "check")
    assert result.returncode == 1 and result.stderr.count("Cargo.toml:") == 1
    assert "main.crn:" not in result.stderr, result.stderr
    source.write_text(program + "\n\ndef bad(xs: list[int]):\n    xs.append(1)\n")
    result = cli(source, "check")
    assert result.stderr.count("Cargo.toml:") == 1
    assert result.stderr.count("main.crn:") == 1 and "mutable" in result.stderr, result.stderr


def test_unavailable_crate_in_neighbor(tmp_path: Path):
    """A local function's signature is available even if its Rust dependency is not."""
    (tmp_path / "Cargo.toml").write_text("[dependencies\n")
    (tmp_path / "helper.crn").write_text(
        "from rust.strsim import levenshtein\n\n"
        'def f(n: int):\n    print(levenshtein("a", "b"), n)\n'
    )
    source = tmp_path / "main.crn"
    source.write_text('from .helper import f\n\ndef main():\n    f("wrong")\n')
    result = cli(source, "check")
    assert result.returncode == 1 and result.stderr.count("Cargo.toml:") == 1
    assert "helper.crn" not in result.stderr and "main.crn:4:" in result.stderr, result.stderr
    assert "int" in result.stderr and "str" in result.stderr


def test_invalid_settings_and_syntax(tmp_path: Path):
    (tmp_path / "Cargo.toml").write_text('package.metadata.carnelian.int = "narrow"\n')
    source = tmp_path / "main.crn"
    source.write_text("def f(x):\n    pass\n")
    result = cli(source, "check")
    assert "Cargo.toml:1:" in result.stderr and "main.crn:1:" in result.stderr
    source.write_text("def f(n: int) -> i32:\n    return n\n")
    assert "main.crn:2:" in cli(source, "check").stderr
    forced = cli(source, "check", "--int", "i32")
    assert "Cargo.toml:1:" in forced.stderr and "main.crn:" not in forced.stderr


def test_same_file_and_settings_change(tmp_path: Path):
    source = tmp_path / "measure.crn"
    source.write_text("""export difference to python


def difference(x: float) -> float:
    return (x + 1.0) - x


def main():
    print(difference(16777216.0))
""")
    for width, wanted in [("f32", "0.0"), ("f64", "1.0")]:
        (tmp_path / "Cargo.toml").write_text(f'[package.metadata.carnelian]\nfloat = "{width}"\n')
        for command in ("check", "steps", "explain", "build", "stubs", "run"):
            result = cli(source, command)
            assert result.returncode == 0, result.stderr
            if width == "f32":
                assert "float=f32" in result.stderr + result.stdout
            if command == "run":
                assert result.stdout.strip() == wanted
        output, _ = said(tmp_path, "import measure; print(measure.difference(16777216.0))")
        assert output == wanted


def test_typed_records(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""from std.json import parse_json, to_json
from std.sqlite import connect


class Row:
    n: int
    f: float


def main():
    r = parse_json[Row]('{"n":2147483647,"f":16777217}') or stop
    print(r.n, r.f)
    db = connect(":memory:") or stop
    db.execute(t"CREATE TABLE data (n INTEGER, f REAL)") or stop
    db.execute(t"INSERT INTO data VALUES ({r.n}, {r.f})") or stop
    rows = db.rows[Row](t"SELECT n, f FROM data") or stop
    print(to_json(rows[0]))
""")
    run = cli(source, "run", "--int", "i32", "--float", "f32")
    assert run.returncode == 0, run.stderr
    line, data = run.stdout.splitlines()
    assert line == "2147483647 16777216.0"
    assert json.loads(data) == {"n": 2147483647, "f": 16777216.0}


def test_sqlite_requires_a_storage_choice(tmp_path: Path):
    source = tmp_path / "main.crn"
    program = """from std.sqlite import connect


def main():
    n = 2 ** 40
    db = connect(":memory:") or stop
    db.execute(t"CREATE TABLE data (value INTEGER)") or stop
    db.execute(t"INSERT INTO data VALUES ({n})") or stop
"""
    source.write_text(program)
    bad = cli(source, "check", "--int", "bigint")
    assert bad.returncode != 0
    assert "i64(n)" in bad.stderr and "str(n)" in bad.stderr, bad.stderr
    source.write_text(program.replace("{n}", "{i64(n)}"))
    checked = cli(source, "run", "--int", "bigint")
    assert checked.returncode == 0, checked.stderr


def test_arbitrary_range(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""def main():
    n = 10 ** 40
    print(list(range(n, n + 2)))
    print((2 ** 2000) / (2 ** 2000))
    print(123456789012345678901234567890)
    print([1, 2, 3][-n:n], -3 >> n, 16777217 != f32(16777216))
""")
    run = cli(source, "run", "--int", "bigint")
    assert run.returncode == 0, run.stderr
    assert run.stdout.splitlines() == [
        str([10**40, 10**40 + 1]),
        "1.0",
        "123456789012345678901234567890",
        "[1, 2, 3] -1 True",
    ]


def test_checked_intermediate(tmp_path: Path):
    source = tmp_path / "main.crn"
    source.write_text("""def main():
    print(list(range(2147483646, 2147483647, 2)))
    print(1e38 * 10.0)
    n: int = 2147483647
    print(i64(n + 1) - 1)
""")
    run = cli(source, "run", "--int", "i32", "--float", "f32")
    assert run.returncode != 0
    assert run.stdout == "[2147483646]\ninf\n", run.stderr
    assert "main.crn:5" in run.stderr
