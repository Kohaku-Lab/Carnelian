"""A Python export can borrow numerical arrays without changing what a list does."""

import ctypes
import subprocess
import sys
from array import array

import pytest
from crates import build_extension, to_rust

MODULE = """
export total, scale, grow, saved, pair, add, fail, parse, two, owned, move, byte_count to python
export replace, truncate, keep, count, first, bump, shared to python
export made, grouped, defaulted, mixed, pick, Meter to python


def total(xs: list[float]) -> float:
    return sum(xs)


def made(xs: list[int]) -> list[list[int]]:
    return [xs for _ in range(2)]


def grouped(xs: list[int]) -> dict[int, list[int]]:
    return {i: xs for i in range(2)}


def defaulted(xs: list[float] = [1.0]) -> float:
    other = xs
    return other[0]


def mixed(xs: list[float], ys: list[float] = [0.0]) -> tuple[list[float], list[float]]:
    return xs, ys


def pick(mutable xs: view list[float], ys: list[float] = [3.0]):
    xs[0] = ys[0]


class Meter:
    offset: float

    def read(self, xs: list[float] = [1.0]) -> float:
        return xs[0] + self.offset


def scale(mutable xs: view list[float], factor: float):
    for i in range(len(xs)):
        xs[i] *= factor


def grow(mutable xs: view list[float]):
    xs[0] = 99.0
    resize(xs)


def resize(mutable xs: view list[float]):
    if len(xs) > 1:
        xs.append(1.0)
        xs.pop()


def saved(xs: list[float]) -> list[float]:
    return xs


def owned(xs: own list[int]) -> own list[int]:
    return xs


def pair(xs: view list[float], ys: list[float]) -> float:
    result = 0.0
    for x, y in zip(xs, ys):
        result += x * y
    return result


def add(mutable xs: view list[float], ys: list[float]):
    for i in range(len(xs)):
        xs[i] += ys[i]


def two(mutable xs: view list[float], mutable ys: view list[float]):
    xs[0] = 10.0
    ys[0] = 11.0
    assert False, "after both writes"


def fail(mutable xs: view list[float]):
    xs[0] = 42.0
    assert False, "after update"


def parse(mutable xs: view list[float], text: str) -> int raise ParseError:
    xs[0] = 3.0
    return int(text) or raise


def move(mutable xs: view list[int]):
    xs[0], xs[-1] = xs[-1], xs[0]
    xs.reverse()


def replace(mutable xs: view list[int]):
    xs[1:] = [1]


def truncate(mutable xs: view list[int]):
    del xs[1:]


def keep(xs: list[int]) -> list[list[int]]:
    rows: list[list[int]] = []
    rows.append(xs)
    return rows


def count(xs: list[int]) -> int:
    return xs.count(4)


def head(xs: list[int]) -> int:
    return xs[0]


def increment(mutable xs: view list[int]):
    xs[0] += 1


def first(xs: list[int]) -> int:
    return head(xs)


def bump(mutable xs: view list[int]):
    increment(xs)


def shared(xs: list[int], mutable ys: list[int], zs: list[int]) -> int:
    ys[0] += zs[0]
    return xs[0]


def byte_count(mutable xs: view list[float], ys: list[u8]) -> int:
    xs[0] = 0.0
    return len(ys)
"""


@pytest.fixture(scope="module")
def arrays(tmp_path_factory):
    """The list and array calls below all use one compiled module."""
    source = tmp_path_factory.mktemp("arrays") / "samples.crn"
    source.write_text(MODULE, encoding="utf-8")
    rust = to_rust(source)
    assert "xs: &mut [f64]" in rust and "xs: &[f64]" in rust
    return build_extension("samples", rust)


def test_list_and_native_storage(arrays):
    xs = array("d", [2, 3, 4])
    for values in (xs, memoryview(xs), (ctypes.c_double * 3)(2, 3, 4), list(xs)):
        assert arrays.total(values) == 9
        arrays.scale(values, 2.0)
        assert arrays.total(values) == 18
        arrays.scale(values, 0.5)
    assert arrays.total(memoryview(xs).toreadonly()) == 9
    assert arrays.total(array("d")) == 0
    ints = array("q", [1, 2, 3, 4])
    arrays.move(ints)
    assert ints.tolist() == [1, 3, 2, 4]


def test_retained_and_owned_inputs_are_independent(arrays):
    xs, ys = array("d", [2.0]), array("q", [2**60 + 1])
    saved, owned = arrays.saved(xs), arrays.owned(ys)
    xs[0] = ys[0] = 0
    assert saved == [2.0] and owned == [2**60 + 1]


def test_explain_names_the_array_that_is_copied(tmp_path):
    """One that stays is copied, and one that is only read is not."""
    source = tmp_path / "stays.crn"
    source.write_text(
        "export keep, count to python\n\n\n"
        "def keep(kept: list[int]) -> list[list[int]]:\n    return [kept]\n\n\n"
        "def count(seen: list[int]) -> int:\n    return seen.count(4)\n",
        encoding="utf-8",
    )
    command = [sys.executable, "-m", "carnelian", "explain", str(source)]
    said = subprocess.run(command, capture_output=True, encoding="utf-8", check=True).stdout
    assert "copy: `kept` is copied" in said and "Python array" in said
    assert "`seen`" not in said


def test_comprehension_retains_a_handle_not_a_slice(arrays):
    for source in ([2], array("q", [2])):
        for collect in (arrays.made, arrays.grouped):
            result = collect(source)
            assert result[0] is result[1]
            result[0].append(7)
            assert result[1] == [2, 7] and list(source) == [2]


def test_omission_is_not_an_explicit_array_or_none(arrays):
    xs = array("d", [4, 5])
    assert arrays.defaulted() == 1 and arrays.defaulted(xs=xs) == 4
    with pytest.raises(TypeError, match="astype"):
        arrays.defaulted(array("f", [3]))
    with pytest.raises(ValueError, match="ascontiguousarray"):
        arrays.defaulted(memoryview(xs)[::-1])
    with pytest.raises(TypeError):
        arrays.defaulted(None)
    with pytest.raises(ValueError, match="overlap"):
        arrays.pick(xs, ys=xs)
    assert xs[0] == 4
    arrays.pick(xs)
    assert xs[0] == 3


def test_retained_identity_is_per_object_not_per_address(arrays):
    xs = array("d", [4])
    for source in (xs, list(xs), memoryview(xs)):
        a, b = arrays.mixed(source, source)
        assert a is b
        a[0] = 7
        assert b == [7] and list(source) == [4]
    a, b = arrays.mixed(memoryview(xs), memoryview(xs))
    assert a == b and a is not b
    assert arrays.mixed(xs) == ([4], [0])


def test_methods_accept_sequences_but_do_not_silently_copy_buffers(arrays):
    meter = arrays.Meter(2.0)
    assert meter.read() == 3 and meter.read((5.0,)) == 7
    with pytest.raises(TypeError, match="pass a list"):
        meter.read(array("d", [1.0]))


def test_helpers_retention_and_slice_targets(arrays):
    xs = array("q", [4, 3, 4])
    for resize in (arrays.truncate, arrays.replace):
        with pytest.raises(TypeError, match="change the length"):
            resize(xs)
    assert xs.tolist() == [4, 3, 4]
    assert arrays.count(xs) == 2
    kept = arrays.keep(xs)
    arrays.bump(xs)
    assert arrays.first(xs) == 5
    assert kept == [[4, 3, 4]]


def test_ordinary_lists_share_edits_during_an_array_loan(arrays):
    xs, ys = array("q", [5]), [3]
    assert arrays.shared(ys, ys, xs) == 8 and ys == [8]
    assert arrays.shared(xs, ys, ys) == 5 and ys == [16]


def test_check_every_range_before_either_write(arrays):
    xs = array("d", [1, 2, 3, 4])
    data = memoryview(xs)
    assert arrays.pair(xs, data) == 30
    with pytest.raises(ValueError, match="overlap"):
        arrays.add(data[1:], data[:-1].toreadonly())
    with pytest.raises(ValueError, match="overlap"):
        arrays.two(data, xs)
    with pytest.raises(ValueError, match="overlap"):
        arrays.byte_count(data, data.cast("B")[1:])
    with pytest.raises(ValueError, match="writable"):
        arrays.two(data[:2], data[2:].toreadonly())
    arrays.add(data[1:1], xs)
    assert xs.tolist() == [1, 2, 3, 4]
    arrays.add(data[:2], data[2:])
    assert xs.tolist() == [4, 6, 3, 4]


def test_fixed_length_and_changes_before_an_error(arrays):
    xs = array("d", [1, 2])
    line = MODULE[: MODULE.index("xs.append")].count("\n") + 1
    with pytest.raises(TypeError, match=f"samples.crn:{line}"):
        arrays.grow(xs)
    assert xs.tolist() == [1, 2]
    ys = list(xs)
    arrays.grow(ys)
    assert ys == [99, 2]
    with pytest.raises(RuntimeError, match="after both writes"):
        arrays.two(ys, xs)
    assert ys[0] == 10 and xs[0] == 11
    for values in (xs, ys):
        with pytest.raises(RuntimeError, match="after update"):
            arrays.fail(values)
        assert values[0] == 42
        with pytest.raises(ValueError):
            arrays.parse(values, "invalid")
        assert values[0] == 3


def test_no_implicit_conversion(arrays):
    for xs in (array("f", [1]), array("q", [1])):
        with pytest.raises(TypeError, match="astype"):
            arrays.total(xs)
        with pytest.raises(TypeError, match="astype"):
            arrays.saved(xs)
    with pytest.raises(TypeError, match="astype"):
        arrays.owned(array("Q", [1]))
    data = memoryview(array("d", range(4)))
    for view in (data[::2], data[::-1], data.cast("B").cast("d", shape=[2, 2])):
        with pytest.raises(ValueError, match="ascontiguousarray"):
            arrays.scale(view, 2.0)
    with pytest.raises(ValueError, match="aligned"):
        arrays.total(memoryview(bytearray(17))[1:].cast("d"))


def test_opposite_byte_order_is_rejected_before_access(arrays):
    other = (
        ctypes.c_double.__ctype_be__ if sys.byteorder == "little" else ctypes.c_double.__ctype_le__
    )
    data = (other * 1)(1.0)
    original = bytes(data)
    with pytest.raises(TypeError, match="astype"):
        arrays.total(data)
    with pytest.raises(TypeError, match="astype"):
        arrays.scale(data, 2.0)
    assert bytes(data) == original


def test_a_loan_keeps_the_gil(tmp_path):
    path = tmp_path / "invalid.crn"
    path.write_text(
        "export size to python(release_gil=True)\n\n\n"
        "def size(xs: list[float] = [1.0]) -> int:\n    return len(xs)\n",
        encoding="utf-8",
    )
    result = subprocess.run(
        [sys.executable, "-m", "carnelian", "check", str(path)], capture_output=True, text=True
    )
    assert result.returncode != 0 and "omit `release_gil=True`" in result.stderr
