"""File constants read in parallel jobs and independent Rust test threads."""

import subprocess
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from crates import MANIFEST, build_extension, environment, to_rust
from test_run import run

TABLE = """LONG = [1, 3, 5]


def is_long(n: int) -> bool:
    return n in LONG


def main():
    print(is_long(3))
    print([is_long(n) together for n in [1, 2, 3]])
"""


def test_table_in_each_worker(tmp_path: Path):
    """A read on the main thread does not preclude later reads inside a job."""
    assert run(tmp_path, TABLE) == (0, "True\n[True, False, True]\n", "")
    assert "static OWNER" not in to_rust(tmp_path / "main.crn")


@pytest.mark.parametrize("imported", [False, True])
def test_defaults_and_shared_fields(tmp_path: Path, imported: bool):
    """Repeated construction preserves identity within each thread and honours used defaults."""
    points = """class Point:
    x: int
    y: int = 7


CENTER = Point(3, 4)


"""
    if imported:
        (tmp_path / "points.crn").write_text(points)
        points = "from .points import CENTER, Point\n\n\n"
    code = points + """class Line:
    start: Point
    end: Point
    label: str = "way"


UP = Point(2)
ROAD = Line(CENTER, UP)
SIZES = [[len("high" + "way"), 3 * 2 + 1]]


def same(i: int) -> bool:
    return ROAD.start is CENTER and ROAD.end is UP and UP.y == SIZES[0][i]


def main():
    print(same(0))
    print([same(i) together for i in [0, 1]])
"""
    assert run(tmp_path, code) == (0, "True\n[True, True]\n", "")
    rust = to_rust(tmp_path / "main.crn")
    assert "static OWNER" not in rust and "once_for_all" not in rust


def test_constant_initialized_once(tmp_path: Path):
    """A file is read once, even when the first reader is a worker."""
    (tmp_path / "config.txt").write_text("tea\nmilk\n")
    code = """from rust.std.thread import spawn


def path() -> str:
    print("reading")
    return "config.txt"


CONFIG = (read_text(path()) or stop).splitlines()


def item(index: int) -> str:
    return CONFIG[index]


def main():
    a = spawn(lambda: item(1))
    b = spawn(lambda: item(0))
    c = spawn(lambda: item(1))
    print(a.join() or stop, b.join() or stop, c.join() or stop)
"""
    assert run(tmp_path, code) == (0, "reading\nmilk tea milk\n", "")
    assert "crn::once_for_all(" in to_rust(tmp_path / "main.crn")


LOCAL = """def config() -> list[list[int]]:
    print("reading")
    return [[1, 2, 3]]


CONFIG = config()


def lookup(key: int) -> int:
    return CONFIG[0][key]


def read(key: int) -> int:
    return lookup(key)


"""


@pytest.mark.parametrize("split", [False, True])
@pytest.mark.parametrize(
    "job",
    [
        "    print([read(n) together for n in [1, 2]])",
        "    together:\n        a = read(1)\n        b = read(2)\n    print(a, b)",
        "    job = spawn(lambda: read(1))\n    print(job.join() or stop)",
    ],
)
def test_bound_constant(tmp_path: Path, split: bool, job: str):
    """A second thread stops rather than repeating an effect or sharing a local handle."""
    header = "from rust.std.thread import spawn\n" if "spawn" in job else ""
    if split:
        (tmp_path / "loader.crn").write_text(LOCAL)
        header += "from .loader import read\n\n\n"
    else:
        header += "\n\n" + LOCAL
    code = header + "def main():\n    print(read(0))\n" + job + "\n"
    status, output, why = run(tmp_path, code)
    assert status != 0 and "this constant belongs to another thread" in why, why
    assert output == "reading\n1\n"


@pytest.mark.parametrize(
    "body",
    [
        "    return CONFIG[0][key]",
        "    f = lambda k: lookup(k)\n    return f(key)",
        "    def f(k: int) -> int:\n        return lookup(k)\n    return f(key)",
    ],
)
def test_worker_dependencies(tmp_path: Path, body: str):
    """A direct import or a local callback cannot hide a thread-bound table."""
    if "CONFIG" in body:
        (tmp_path / "loader.crn").write_text(LOCAL)
        source = "from .loader import CONFIG\n\n\n"
    else:
        source = LOCAL.split("def read(")[0]
    source += f"def read(key: int) -> int:\n{body}\n\n\n"
    source += "def main():\n    print(read(0))\n    print([read(n) together for n in [1, 2]])\n"
    status, output, why = run(tmp_path, source)
    assert status != 0 and "this constant belongs to another thread" in why, why
    assert output == "reading\n1\n"


def test_local_reader(tmp_path: Path):
    """A local use of the same initializer remains valid."""
    code = LOCAL + "def main():\n    print(read(1), read(2))\n"
    assert run(tmp_path, code) == (0, "reading\n2 3\n", "")


def test_python_table(tmp_path: Path):
    """An exported reader can be called on the first thread and then on another one."""
    source = tmp_path / "read_table.crn"
    text = TABLE.split("def main():")[0]
    source.write_text("export is_long to python\n\n" + text)
    extension = build_extension("read_table", to_rust(source))
    assert extension.is_long(3)
    with ThreadPoolExecutor(max_workers=1) as pool:
        assert list(pool.map(extension.is_long, (1, 2, 3))) == [True, False, True]


def test_datetime_on_rust_test_threads(tmp_path: Path):
    """Independent Rust tests use the same calendar tables without a thread restriction."""
    src = tmp_path / "src"
    src.mkdir()
    program = src / "calendar.crn"
    program.write_text("""from std.datetime import Date


def day() -> str:
    return Date(2024, 2, 29).strftime("%A %B %d")
""")
    rust = to_rust(program) + """
#[test]
fn one() { assert_eq!(day(), "Thursday February 29"); }
#[test]
fn two() { assert_eq!(day(), "Thursday February 29"); }
"""
    (src / "lib.rs").write_text(rust, encoding="utf8")
    manifest = MANIFEST.replace("NAME", "calendar-threads")
    (tmp_path / "Cargo.toml").write_text(manifest, encoding="utf8")
    cmd = ["cargo", "test", "--offline", "--quiet", "--lib", "--", "--test-threads=2"]
    result = subprocess.run(cmd, cwd=tmp_path, env=environment(), text=True, capture_output=True)
    assert result.returncode == 0, result.stdout + result.stderr
    assert "2 passed" in result.stdout
