"""An extension passes views to Rust and moves owned data over the Python boundary."""

from types import ModuleType

import pytest
from crates import build_extension, to_rust

MODULE = """
export sizes, change, items, words, seen, upper, raw, lengths to python
export total, extend to python
export add, fail, halt to python(release_gil=True)
export Book, limit, initial to python
export Player, Scores, Late, heal, heal_from, late, fresh, found, some_rows, first_of to python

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


class Late(Exception):
    pass


class Player:
    hp: int
    tags: list[int] = []

    def meets(self, mutable other: view Player) -> int:
        other.hp -= self.hp
        return other.hp


class Scores:
    all: own list[int]
    by_name: own dict[str, int]
    players: own list[Player]
    more: own list[list[int]] | None
    _best: own Player | None = None

    def grow(mutable self):
        self.all.append(9)
        self.by_name["new"] = 9
        self._best = Player(9)


def heal(mutable one: view Player, by: int = 1) -> int:
    one.hp += by
    one.tags.append(by)
    return one.hp


def heal_from(mutable one: view Player, other: view Player):
    one.hp += other.hp


def late(mutable one: view Player) raise Late:
    one.hp = 0
    raise Late()


def fresh(hp: int) -> own Player:
    return Player(hp)


def found(hp: int) -> own Player | None raise Late:
    if hp < 0:
        raise Late()
    return Player(hp) if hp > 0 else None


def some_rows(rows: own list[list[int]] | None) -> own list[list[int]] | None:
    return rows


def first_of(players: view list[own Player]) -> int:
    return players[0].hp
"""


@pytest.fixture(scope="module")
def views(tmp_path_factory: pytest.TempPathFactory) -> ModuleType:
    """Compile the wrappers and the Rust functions that they call."""
    path = tmp_path_factory.mktemp("views") / "main.crn"
    path.write_text(MODULE, encoding="utf-8")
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
    assert result is xs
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


def test_a_lent_object_changes_for_all_its_names(views: ModuleType):
    ann = views.Player(1)
    same = ann
    assert views.heal(ann, 4) == 5 and views.heal(one=ann) == 6
    assert (same.hp, same.tags, same == ann) == (6, [4, 1], True)

    scores = views.Scores([], {}, [ann], None)
    views.heal(scores.players[0])
    assert ann.hp == 7
    assert views.Player(2).meets(ann) == ann.hp == 5
    with pytest.raises(views.Late):
        views.late(ann)
    assert ann.hp == 0


def test_a_lent_object_is_not_a_second_argument_too(views: ModuleType):
    ann = views.Player(1)
    with pytest.raises(RuntimeError):
        views.heal_from(ann, ann)
    views.heal_from(ann, views.Player(3))
    assert ann.hp == 4


def test_an_object_that_is_handed_over_is_an_ordinary_one(views: ModuleType):
    ann = views.fresh(3)
    views.heal(ann)
    assert type(ann) is views.Player and (ann.hp, ann.tags) == (4, [1])
    assert views.found(0) is None and views.found(2).hp == 2
    with pytest.raises(views.Late):
        views.found(-1)


def test_own_fields_change_where_they_are(views: ModuleType):
    ann = views.Player(1)
    scores = views.Scores([1], {"a": 1}, [ann], [[1]])
    scores.grow()
    ann.hp = 5
    assert (scores.all, scores.by_name) == ([1, 9], {"a": 1, "new": 9})
    assert scores.players[0].hp == 5 and scores.more == [[1]]
    scores.all.append(3)
    scores.by_name["b"] = 2
    assert (scores.all, scores.by_name) == ([1, 9, 3], {"a": 1, "new": 9, "b": 2})

    scores.all, scores.more = [7], None
    assert scores.all == [7] and scores.more is None
    row = [1]
    assert views.some_rows([row, row]) == [[1], [1]] and views.some_rows(None) is None
    assert views.first_of([ann]) == 5
