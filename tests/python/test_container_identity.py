"""An extension sees one container wherever the same object occurs in a call."""

from concurrent.futures import ThreadPoolExecutor
from types import ModuleType

import pytest
from crates import build_extension, to_rust

MODULE = """
export echo, twice, generated, by_key, pair, mixed, reject, fail, halt to python(release_gil=False)
export alone, taken, conflict, both, nested to python(release_gil=False)
export Box to python


class Box:
    rows: list[list[int]]


def echo(rows: list[list[int]]) -> list[list[int]]:
    return rows


def twice(mutable first: list[int], other: list[int]) -> list[int]:
    first.append(2)
    return other


def alone(mutable items: list[int]) -> list[int]:
    items.append(1)
    return items


def taken(items: own list[int], other: list[int]) -> own list[int]:
    items.append(1)
    return items


def conflict(mutable first: view list[int], other: list[int]) -> list[int]:
    first.append(2)
    return other


def both(mutable first: list[int], mutable other: list[int]):
    first.append(2)
    other.append(3)


def nested(mutable first: list[int], other: tuple[list[int], int]) -> list[int]:
    first.append(4)
    return other[0]


def generated() -> list[list[int]]:
    row = [1]
    return [row, row]


def by_key(groups: dict[str, list[int]]) -> dict[str, list[int]]:
    return groups


def pair(rows: tuple[list[int], list[int]]) -> tuple[list[int], list[int]]:
    return rows


def mixed(first: list[int], second: list[float]) -> tuple[list[int], list[float]]:
    return first, second


def reject(mutable first: list[int], second: list[float]) -> list[float]:
    first.append(2)
    return second


def fail(mutable first: list[int], _other: list[int], text: str) -> int raise ParseError:
    first.append(3)
    return int(text) or raise


def halt(mutable first: list[int], other: list[int], ok: bool) -> list[int]:
    first.append(4)
    assert ok, "test stop"
    return other
"""


@pytest.fixture(scope="module")
def containers(tmp_path_factory: pytest.TempPathFactory) -> ModuleType:
    """Build a binding and its real Rust application code together."""
    path = tmp_path_factory.mktemp("identity") / "main.crn"
    path.write_text(MODULE, encoding="utf-8")
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("CARNELIAN_STEPS", "1")
        patch.setenv("CARNELIAN_FORM", "1")
        return build_extension("container_identity", to_rust(path))


def test_repeated_input_and_result(containers: ModuleType):
    """Check aliases in each direction, distinguishing equal but separate objects."""
    row = [1]
    result = containers.echo([row, row, [1]])
    assert result == [[1], [1], [1]]
    assert result[0] is result[1] and result[0] is not result[2]
    built = containers.generated()
    assert built[0] is built[1]
    groups = containers.by_key({"a": row, "b": row})
    assert groups["a"] is groups["b"]
    first, second = containers.pair((row, row))
    assert first is second


def test_fields_keep_repeated_children(containers: ModuleType):
    """Each field read makes a snapshot with the same aliasing as its contents."""
    box = containers.Box([[1]] * 2)
    rows = box.rows
    assert rows[0] is rows[1]
    box.rows = [[2]] * 2
    rows = box.rows
    assert rows[0] is rows[1] and rows[1] == [2]


def test_shared_box(containers: ModuleType):
    """Both threads see the same fields, with the same repeated children."""
    box = containers.Box([[1]] * 2)
    with ThreadPoolExecutor(max_workers=1) as pool:
        rows = pool.submit(getattr, box, "rows").result()
        assert rows[0] is rows[1]
        pool.submit(setattr, box, "rows", [[2]] * 2).result()
    rows = box.rows
    assert rows == [[2], [2]] and rows[0] is rows[1]


def test_mutable_argument_is_visible_through_another(containers: ModuleType):
    """A second parameter sees the first parameter's edits, also on exceptional exits."""
    row = [1]
    assert containers.twice(row, row) is row
    assert row == [1, 2]
    other = [1]
    assert containers.twice(row, other) == [1]
    assert row == [1, 2, 2]
    with pytest.raises(ValueError):
        containers.fail(row, row, "bad")
    with pytest.raises(RuntimeError, match="test stop"):
        containers.halt(row, row, False)
    assert row == [1, 2, 2, 3, 4]


def test_storage_and_overlap(containers: ModuleType):
    """An owned value is separate, but a view cannot overlap an edit."""
    row = [0]
    assert containers.alone(row) is row
    assert row == [0, 1]
    assert containers.taken(row, [0]) == [0, 1, 1]
    with pytest.raises(ValueError, match="view"):
        containers.conflict(row, row)
    assert row == [0, 1]
    containers.both(row, row)
    assert containers.nested(row, (row, 0)) is row
    assert row == [0, 1, 2, 3, 4]


def test_type_conflicts_and_cycles(containers: ModuleType):
    """Only read-only arguments may independently convert the same input to different types."""
    row = [1]
    a, b = containers.mixed(row, row)
    assert type(a[0]) is int and type(b[0]) is float
    with pytest.raises(TypeError, match="two types"):
        containers.reject(row, row)
    assert row == [1]
    recursive = []
    recursive.append(recursive)
    with pytest.raises(TypeError, match="holds itself"):
        containers.echo(recursive)
