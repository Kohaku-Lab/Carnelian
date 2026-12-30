"""An extension passes views to Rust and moves owned data over the Python boundary."""

import os
from types import ModuleType

import pytest
from crates import build_extension, to_rust

MODULE = """
export sizes, change, items, words, seen, upper, raw, lengths to python
export total, add, extend, fail, halt to python(release_gil=True)
export Book, limit, initial to python

LIMIT = 11


def extend(mutable xs: list[int], more: list[int]) -> list[int]:
    xs.extend(more)
    return xs


def fail(mutable xs: list[int], n: str) -> int raise ParseError:
    xs.append(3)
    return int(n) or raise


def halt(mutable xs: list[int]):
    xs.append(4)
    assert len(xs) == 0, "not empty"


class Book:
    tags: list[str] = []
    pages: dict[str, int] = {}

    def record(mutable self):
        self.tags.append("new")
        self.pages["new"] = 1


def limit(n: int = LIMIT) -> int:
    return n


def initial(values: list[int] = [3, 6]) -> int:
    return values[1]


def sizes(xs: view list[int], ds: view dict[str, int], ss: view set[int]) -> int:
    return len(xs) + len(ds) + len(ss)


def change(mutable xs: view list[int], mutable ds: view dict[str, int], mutable ss: view set[int]):
    xs.append(10)
    ds["n"] = 2
    ss.add(5)


def items(xs: own list[int]) -> own list[int]:
    return xs


def words(xs: own dict[str, int]) -> own dict[str, int]:
    return xs


def seen(xs: own set[int]) -> own set[int]:
    return xs


def upper(s: own str) -> own str:
    return s.upper()


def raw(s: own bytes) -> own bytes:
    return s


def lengths(s: str, b: bytes) -> int:
    return len(s) + len(b)


def total(xs: view list[int]) -> int:
    return sum(xs)


def add(mutable xs: view list[int]):
    xs.append(11)
"""


@pytest.fixture(scope="module")
def views(tmp_path_factory: pytest.TempPathFactory) -> ModuleType:
    """Compile the wrappers and the Rust functions that they call."""
    path = tmp_path_factory.mktemp("views") / "main.crn"
    path.write_text(MODULE, encoding="utf-8")
    with pytest.MonkeyPatch.context() as patch:
        patch.setenv("CARNELIAN_STEPS", "1")
        return build_extension("views", to_rust(path))


def test_defaults_get_their_own_containers(views: ModuleType):
    first = views.Book()
    first.record()
    second = views.Book()
    assert first.tags == ["new"] and first.pages == {"new": 1}
    assert second.tags == [] and second.pages == {}
    assert views.limit() == 11 and views.limit(4) == 4
    assert views.initial() == 6 and views.initial([2, 8]) == 8


def test_views_change_the_original_containers(views: ModuleType):
    xs, ds, ss = [3], {"other": 7}, {6}
    assert views.sizes(xs, ds, ss) == 3
    views.change(xs, ds, ss)
    assert (xs, ds, ss) == ([3, 10], {"other": 7, "n": 2}, {5, 6})
    assert views.sizes(xs, ds, ss) == 6
    views.add(xs)
    assert xs == [3, 10, 11] and views.total(xs) == 24


def test_detached_collections_are_written_back_even_on_error(views: ModuleType):
    xs = [1]
    result = views.extend(xs, [2])
    assert xs == result == [1, 2]
    with pytest.raises(ValueError):
        views.fail(xs, "bad")
    assert xs == [1, 2, 3]
    if os.getenv("CARNELIAN_FORM"):
        assert result is xs
    else:
        assert result == [1, 2]
    with pytest.raises(RuntimeError, match="not empty"):
        views.halt(xs)
    assert xs == [1, 2, 3, 4]


def test_owned_results_are_independent(views: ModuleType):
    xs, ds, ss = [3], {"hi": 7}, {6}
    out = views.items(xs), views.words(ds), views.seen(ss)
    xs.clear()
    ds.clear()
    ss.clear()
    assert out == ([3], {"hi": 7}, {6})
    assert views.upper("Hi") == "HI"
    assert views.raw(b"\xff\0") == b"\xff\0"
    assert views.lengths("abc", b"\xff\0") == 5
