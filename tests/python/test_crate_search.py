"""A byte-oriented parallel search, with the same inputs for both Rust binaries."""

import subprocess
import sys
from pathlib import Path

import pytest
from test_crate_workers import binaries, project, refused

PRELUDE = """from rust.rayon.iter import IntoParallelRefIterator, ParallelIterator
from rust.std.mem import drop


def main():
    xs = [1, 2, 3]
"""


def test_parallel_search(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Every file counts, including nested paths and bytes that are not UTF-8."""
    folder = project(tmp_path, "parallel_search", monkeypatch)
    manifest = folder / "Cargo.toml"
    with manifest.open("a", encoding="utf-8") as file:
        file.write('\n[features]\ndefault = ["carnelian-std/own"]\n')
    hand, made = binaries(folder, "parallel-search")
    data = tmp_path / "data"
    (data / "nested").mkdir(parents=True)
    (data / "empty").mkdir()
    (data / "tea").write_bytes(b"tea tea TEA")
    (data / "nested" / "more").write_bytes(b"\xffteatea")
    (data / "other").write_bytes(b"aaaaa")
    for binary in (hand, made):
        for root, pattern, expected in [
            (data, "tea", b"files 3 matches 4"),
            (data, "(?i)tea", b"files 3 matches 5"),
            (data, "aa", b"files 3 matches 2"),
            (data / "empty", "tea", b"files 0 matches 0"),
        ]:
            output = subprocess.check_output([binary, pattern, root], timeout=10)
            assert output.strip() == expected
        bad = subprocess.run([binary, "[", data], capture_output=True, timeout=10)
        assert bad.returncode != 0 and not bad.stdout and bad.stderr


def test_parallel_search_points_to_both_types(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """A list of local handles is not a Rust slice of the pointed-to data."""
    folder = project(tmp_path, "parallel_search", monkeypatch)
    main = folder / "main.crn"
    shared = main.read_text(encoding="utf-8").replace("list[own PathBuf]", "list[PathBuf]")
    main.write_text(shared, encoding="utf-8")
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", "main.crn"],
        cwd=folder,
        capture_output=True,
        encoding="utf-8",
    )
    assert result.returncode == 1, result.stderr
    for fragment in (
        "main.crn:38:24",
        "`files_under` on line 18",
        "`paths` on line 20",
        "list[own PathBuf]",
    ):
        assert fragment in result.stderr, result.stderr


def test_held_mapping(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Renaming and chaining concrete adapters retains loans until reduction or drop."""
    folder = project(tmp_path, "parallel_search", monkeypatch)
    main = folder / "main.crn"
    main.write_text(
        PRELUDE + """    mapped = xs.par_iter().map(lambda x: x + 1)
    another = mapped
    second = another.map(lambda x: x * 2)
    total: int = second.sum()
    xs.append(4)
    more = xs.par_iter().map(lambda x: x + 1)
    drop(more)
    xs.append(5)
    half: float = xs.par_iter().map(lambda x: x * 0.5).sum()
    print(total, len(xs), half)
""",
        encoding="utf-8",
    )
    _, made = binaries(folder, "parallel-search")
    assert subprocess.check_output([made], timeout=10).strip() == b"18 5 7.5"


def test_parallel_collection(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """Workers produce owned values in order, releasing their input once collected."""
    folder = project(tmp_path, "parallel_search", monkeypatch)
    main = folder / "main.crn"
    mapped = PRELUDE + '    names = xs.par_iter().map(lambda x: f"item{x}")\n'
    main.write_text(
        mapped + """    results: list[str] = names.collect()
    xs.append(4)
    for item in results:
        print(item)
    print(len(xs))
""",
        encoding="utf-8",
    )
    _, made = binaries(folder, "parallel-search")
    assert subprocess.check_output([made], timeout=10).splitlines() == [
        b"item1",
        b"item2",
        b"item3",
        b"4",
    ]
    for output in ["results", "results: list[int]"]:
        refused(folder, mapped + f"    {output} = names.collect()\n", "collect needs a list")
    refused(
        folder,
        mapped + "    xs.append(5)\n    results: list[str] = names.collect()\n",
        "still borrows the items",
    )
    refused(folder, PRELUDE + "    items: list[int] = xs.par_iter().collect()\n", "collect needs")


def test_refused_adapters(tmp_path: Path, monkeypatch: pytest.MonkeyPatch):
    """A list and all its aliases are read-only while workers can see it."""
    folder = project(tmp_path, "parallel_search", monkeypatch)
    for name in ("xs", "other"):
        refused(
            folder,
            PRELUDE + f"""    other = xs
    mapped = xs.par_iter().map(lambda x: x + 1)
    second = mapped.map(lambda x: x + 2)
    alias = second
    {name}.append(4)
    total: int = alias.sum()
    print(total)
""",
            "still borrows the items",
        )
    refused(folder, PRELUDE + "    total = xs.par_iter().sum()\n", "total: int")
    refused(
        folder,
        PRELUDE + """    mapped = [1, 2].par_iter().map(lambda x: x + 1)
    total: int = mapped.sum()
    print(total)
""",
        "give it one on a line before",
    )
    refused(
        folder,
        PRELUDE + """    mapped = xs.par_iter().map(lambda x: [x])
    drop(mapped)
""",
        "cannot be sent between threads",
    )
    refused(
        folder,
        PRELUDE + """    values = [4]
    total: int = xs.par_iter().map(lambda x: x + values[0]).sum()
    print(total)
""",
        "local pointer",
    )
    refused(
        folder,
        PRELUDE.replace("IntoParallelRefIterator, ", "") + "    it = xs.par_iter()\n",
        "import IntoParallelRefIterator",
    )
