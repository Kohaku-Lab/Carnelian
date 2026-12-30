"""What `export` lines name, used from Python."""

import ast
import copy
import inspect
import json
import os
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, build_without_python, to_rust

STEPS = os.getenv("CARNELIAN_STEPS") == "1"
TEAM = Path(__file__).resolve().parents[1] / "corpus" / "python" / "team"


@pytest.fixture(scope="module")
def team() -> ModuleType:
    return build_extension("team", to_rust(TEAM / "main.crn"))


def test_positional_and_named_collections():
    """Python collects extra arguments and enforces keyword-only parameters."""
    module = build_extension("variadic", to_rust(TEAM.parent / "variadic" / "main.crn"))
    assert module.total(1) == 1
    assert module.total(1, 2, 3, extra=4, scale=2) == 20
    assert module.total(1, *[2, 3], **{"extra": 4}) == 10
    assert module.only(limit=5) == 5
    assert module.collect("x", "y") == "x,y"
    assert str(inspect.signature(module.total)) == "(base, *items, scale=1, **options)"
    item = module.Item(3)
    assert item.plus(1, 2, scale=2) == 12
    module.add(item, module.Item(4), module.Item(5))
    assert item.value == 12
    if STEPS:
        module.add(item, item)
        assert item.value == 24
    else:
        with pytest.raises(ValueError):
            module.add(item, item)
    for invalid in [
        lambda: module.only(1, 2),
        lambda: module.only(),
        lambda: module.total(1, "bad"),
        lambda: module.total(1, x="bad"),
    ]:
        with pytest.raises(TypeError):
            invalid()


def test_computed_defaults(tmp_path: Path):
    """Omitted Python arguments run the factory, but explicitly given None stays None."""
    source = tmp_path / "defaults.crn"
    source.write_text(
        """
export Point, moved, label, maybe to python

class Point:
    LABEL = _name()
    x: int

def moved(by: Point = Point(1)) -> int:
    return by.x

def _name() -> str:
    return "base"

def label(text: str = _name()) -> str:
    return text

def maybe(x: int | None = moved()) -> int | None:
    return x
""",
        encoding="utf-8",
    )
    module = build_extension("defaults", to_rust(source))
    assert module.Point.LABEL == "base"
    assert module.moved() == 1 and module.moved(module.Point(4)) == 4
    assert module.label() == "base" and module.label(text="other") == "other"
    assert module.maybe() == 1 and module.maybe(None) is None
    assert inspect.signature(module.moved).parameters["by"].default is Ellipsis


def test_recursive_class_in_python():
    """Exported recursive classes construct, read, mutate, compare, and copy cleanly in Python."""
    program = """
export Node, total to python

class Node:
    value: int
    next: Node | None = None

def total(head: Node | None) -> int:
    out = 0
    cur = head
    while cur is not None:
        out += cur.value
        cur = cur.next
    return out
"""
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "chain.crn"
        source.write_text(program, encoding="utf-8")
        module = build_extension("chain", to_rust(source))

    head = module.Node(1, module.Node(2, module.Node(3)))
    assert module.total(head) == 6
    assert head.next.value == 2
    assert head == copy.copy(head)

    head.next = module.Node(10)
    assert module.total(head) == 11
    head.next = None
    assert head.next is None and module.total(head) == 1


def test_distinct_scalars_go_over_as_values():
    """Nominal scalar types keep their base representation and range in Python."""
    module = build_extension("distinct", to_rust(TEAM.parent / "distinct" / "main.crn"))
    ticket = module.issue(2**64 - 1, "admit")
    assert ticket.event == 2**64 - 1 and ticket.name == "admit"
    ticket.event = 1
    assert ticket.event == 1
    assert module.labels([0, 42], "ready") == {0: "ready", 42: "ready"}
    with pytest.raises(OverflowError):
        module.issue(-1, "bad")


def refused(call: Callable[[], object], error: type[Exception]) -> Exception:
    """The error that a call raises."""
    with pytest.raises(error) as raised:
        call()
    return raised.value


def test_rust_alone_needs_no_python(team: ModuleType):
    build_without_python(team.__name__)


def test_defaults_and_named_arguments(team: ModuleType):
    ann, bob = team.User("ann", 3), team.User(name="bob", score=1.5, active=False, tags=["x"])
    eve = team.User("eve", 9.0)

    assert (ann.name, ann.score, ann.active, ann.tags) == ("ann", 3.0, True, [])
    assert team.top_names([ann, bob, eve]) == ["eve", "ann"]
    assert team.top_names(limit=1, users=(ann, eve)) == ["eve"]
    assert (ann.label(), ann.label(before="*")) == ("<ann", "*ann")


def test_an_object_changes_in_place(team: ModuleType):
    ann = team.User("ann", 3)
    same = ann

    ann.rename("anna")
    ann.score += 1
    ann.tags = ["new"]
    assert (same.name, same.score, same.tags) == ("anna", 4.0, ["new"])

    group = team.Team(ann)
    team.promote(group)
    assert group.lead.score == 5.0


def test_a_function_changes_a_list_and_a_dict_of_python(team: ModuleType):
    numbers = [1]
    same = numbers
    team.put(numbers, 5)
    assert same == [1, 5]

    counts = {"b": 1}
    team.count(counts, ["a", "b"])
    assert list(counts.items()) == [("b", 2), ("a", 1)]


def test_objects_are_compared_shown_and_copied(team: ModuleType):
    ann = team.User("ann", 3)
    assert ann == team.User("ann", 3.0)
    assert ann != team.User("ann", 4)
    assert ann != "ann"
    assert repr(ann) == "User(name='ann', score=3.0, active=True, tags=[])"

    other = copy.deepcopy(ann)
    other.score = 7
    assert ann.score == 3.0


def test_a_change_that_would_be_lost_is_refused(team: ModuleType):
    ann, bob = team.User("ann", 3, tags=["x"]), team.User("bob", 5)
    group = team.Team(ann, [bob], {"a": 1})

    # Collections in fields are read-only copies.
    assert "`list(...)`" in str(refused(lambda: ann.tags.append("y"), TypeError))
    assert "`dict(...)`" in str(refused(lambda: group.points.update(b=2), TypeError))
    refused(lambda: team.promote(3), TypeError)
    if STEPS:
        group.lead.rename("x")
        group.members[0].score = 7
        assert (ann.name, bob.score) == ("x", 7)
        team.best([ann, bob]).score = 8
        assert bob.score == 8
        team.by_name([ann])["x"].score = 4
        assert ann.score == 4
        strong = team.strong([ann, bob])
        strong[0].score = 6
        strong.append(ann)
        assert ann.score == 6 and len(strong) == 3
        return

    assert "`copy.copy(...)`" in str(refused(lambda: group.lead.rename("x"), TypeError))
    refused(lambda: setattr(group.members[0], "score", 1), TypeError)

    # So does what a function gives back of its arguments.
    refused(lambda: setattr(team.best([ann, bob]), "score", 1), TypeError)
    refused(lambda: setattr(team.by_name([ann])["ann"], "score", 1), TypeError)
    strong = team.strong([ann, bob])
    refused(lambda: setattr(strong[0], "score", 1), TypeError)
    strong.append(ann)


def test_a_copy_is_not_given_to_be_changed(team: ModuleType):
    group = team.Team(team.User("ann", 3), points={"a": 1})
    refused(lambda: team.count(group.points, ["a"]), TypeError)
    refused(lambda: team.promote(team.Team(group.lead).lead), TypeError)
    assert group.points == {"a": 1}


def test_what_changes_is_not_there_twice(team: ModuleType):
    numbers, ann = [1, 2], team.User("ann", 3)

    if STEPS and os.getenv("CARNELIAN_FORM"):
        shared = [1, 2]
        assert team.move_all(shared, shared) == 1
        assert shared == []
        assert team.move_all(numbers, [], numbers) == 2
        rest = [1, 2]
        assert team.move_all([], rest, more=rest) == 0
        assert rest == []
    else:
        refused(lambda: team.move_all(numbers, numbers), ValueError)
        refused(lambda: team.move_all(numbers, [], numbers), ValueError)
        refused(lambda: team.move_all([], numbers, more=numbers), ValueError)
    if STEPS:
        assert team.raise_all(ann, [ann]) == 1
        assert team.raise_all(ann, [], {"a": [ann]}) == 1
        assert (numbers, ann.score) == ([1, 2], 5.0)
    else:
        refused(lambda: team.raise_all(ann, [ann]), ValueError)
        refused(lambda: team.raise_all(ann, [], {"a": [ann]}), ValueError)
        assert (numbers, ann.score) == ([1, 2], 3.0)

    into = [0]
    assert team.move_all(into, numbers) == 1
    assert (into, numbers) == ([0, 1, 2], [])
    assert team.raise_all(ann, [copy.copy(ann)], {"a": []}) == 2

    box = team.Box(2)
    if STEPS:
        box.take_in(1, [box])
        assert box.size == 4
    else:
        refused(lambda: box.take_in(1, [box]), ValueError)
    box.take_in(2, [team.Box(5)], given=3)
    assert box.size == (34 if STEPS else 32)

    xs = []
    team.put_now(xs, xs_now=4, me=1)
    assert xs == [5]


def test_a_copy_can_be_used_as_what_it_is(team: ModuleType):
    ann = team.User("ann", 3, tags=["x"])
    group = team.Team(ann, points={"a": 1})

    assert isinstance(ann.tags, list) and json.dumps(ann.tags) == '["x"]'
    assert team.User("bob", 1, tags=ann.tags).tags == ["x"]
    for own in [list(ann.tags), copy.copy(ann.tags), copy.deepcopy(ann.tags)]:
        own.append("y")
    assert dict(group.points) == copy.deepcopy(group.points) == {"a": 1}

    mine = copy.copy(group.lead)
    mine.score = 9
    group.lead = mine
    assert group.lead.score == 9.0


def test_errors_become_exceptions_with_their_cause(team: ModuleType):
    error = refused(lambda: team.load_port("nowhere.txt"), team.ConfigError)
    assert str(error) == error.message == "cannot read the config"
    assert isinstance(error.__cause__, FileNotFoundError)

    with tempfile.TemporaryDirectory() as folder:
        path = Path(folder) / "port.txt"
        path.write_text("")
        error = refused(lambda: team.load_port(str(path)), team.Missing)
        assert (error.name, error.line, error.__cause__) == ("port", 3, None)

        path.write_text("x")
        refused(lambda: team.load_port(str(path)), ValueError)
        path.write_text(" 80 ")
        assert team.load_port(str(path)) == team.port_or_stop(str(path)) == 80


STOPS = """
import importlib.util, sys
spec = importlib.util.spec_from_file_location("team", sys.argv[1])
team = importlib.util.module_from_spec(spec)
spec.loader.exec_module(team)
try:
    team.port_or_stop("nowhere.txt")
except RuntimeError as error:
    print(error)
"""


def test_a_stop_is_a_runtime_error_and_writes_nothing(team: ModuleType):
    command = [sys.executable, "-X", "utf8", "-c", STOPS, team.__file__]
    ran = subprocess.run(command, capture_output=True, encoding="utf-8", check=True)
    assert "main.crn:" in ran.stdout and ": cannot read the config: " in ran.stdout
    assert ran.stderr == ""


def test_names_that_mean_something_in_rust(team: ModuleType):
    assert team.add_to(1) == "x"
    assert team.add_to(1, type=3, where="here", given_=[]) == "here"
    assert refused(lambda: team.add_to(2, where="y"), team.Missing).name == "y"


def test_none_goes_both_ways(team: ModuleType):
    ann = team.User("ann", 3)
    empty, seat = team.Seat(), team.Seat(ann, notes=["x"])
    assert (empty.user, empty.notes, seat.notes) == (None, None, ["x"])
    assert repr(empty) == "Seat(user=None, notes=None)"

    assert team.seated([empty]) is None
    assert team.seated([empty, seat]) == team.seated([seat], name="ann") == ann
    assert team.seated([seat], "bob") is None
    assert team.total() == 1.0
    assert team.total([1, 2], ann, None) == team.total(user=ann, numbers=(1, 1)) == 6.0

    assert team.scores() is None
    assert team.scores({"a": None, "b": ann}) == {"a": None, "b": ann}

    seat.user = None
    seat.notes = None
    assert seat == empty
    refused(lambda: team.total(numbers=3), TypeError)

    # An optional object follows the same rule as any other object.
    seat.user, seat.notes = ann, []
    refused(lambda: seat.notes.append("y"), TypeError)
    if STEPS:
        seat.user.score = 1.5
        assert ann.score == 1.5
        team.raise_one(ann, ann)
        assert ann.score == 3
    else:
        refused(lambda: setattr(seat.user, "score", 1), TypeError)
        refused(lambda: team.raise_one(ann, ann), ValueError)
    team.raise_one(ann, None)
    team.raise_one(ann, copy.copy(ann))
    assert ann.score == 8.0


def test_docs_come_along(team: ModuleType):
    assert inspect.getdoc(team.User) == 'Somebody with "points".\n\nAnd a second paragraph.'
    assert team.top_names.__doc__ == "The names of those with the most points."
    assert (team.ConfigError.__doc__, team.best.__doc__) == ("The config is wrong.", None)
    assert team.User.rename.__doc__ == "Gives another name."

    stub = ast.parse((TEAM / "expected.pyi").read_text(encoding="utf-8"))
    docs = {one.name: ast.get_docstring(one) for one in stub.body if hasattr(one, "name")}
    for name in ["User", "top_names", "ConfigError"]:
        assert docs[name] == inspect.getdoc(getattr(team, name))


def test_a_class_keeps_its_name_in_python(team: ModuleType):
    assert repr(team.Box(1)) == "Box(size=1, inside=[])"
    error = refused(team.no_option, team.Option)
    assert (type(error).__name__, str(error)) == ("Option", "Option")


def test_wrong_arguments_are_type_errors(team: ModuleType):
    refused(lambda: team.top_names([3]), TypeError)
    refused(lambda: team.halves("12"), TypeError)
    refused(lambda: team.User(2, 3), TypeError)
    refused(lambda: team.User("a", 1, bad=2), TypeError)
    refused(lambda: team.put([1], 2**63), OverflowError)
    assert team.halves([1, 2.5]) == [0.5, 1.25]


def test_the_stub_knows_which_part_is_new(team: ModuleType):
    numbers = [1]
    rows = team.wrapped(numbers, team.Sequence(cls=2))
    rows.append([3])
    if STEPS:
        rows[0].append(4)
        assert rows == [[1, 4], [2], [3]] and numbers == [1]
    else:
        refused(lambda: rows[0].append(4), TypeError)
    assert "-> list[_Sequence[int]]:" in (TEAM / "expected.pyi").read_text(encoding="utf-8")


def names(function: ast.FunctionDef) -> list[str]:
    """The parameters of a function in the stub, without the object of a method."""
    params = [one.arg for one in function.args.args]
    is_method = bool(params) and params[0] in ("self", "cls", "_cls")
    return params[1:] if is_method else params


def test_the_stub_says_what_the_module_has(team: ModuleType):
    stub = ast.parse((TEAM / "expected.pyi").read_text(encoding="utf-8"))
    declared = {
        one.name: one for one in stub.body if isinstance(one, ast.FunctionDef | ast.ClassDef)
    }
    assert set(declared) == {name for name in vars(team) if not name.startswith("__")}

    for name, one in declared.items():
        if isinstance(one, ast.FunctionDef):
            assert names(one) == list(inspect.signature(getattr(team, name)).parameters)
        elif one.bases:
            assert issubclass(getattr(team, name), Exception)
        else:
            methods = {
                inner.name: inner for inner in one.body if isinstance(inner, ast.FunctionDef)
            }
            fields = [inner.target.id for inner in one.body if isinstance(inner, ast.AnnAssign)]
            shown = {*methods, *fields} - {"__new__", "__eq__"}

            own = vars(getattr(team, name))
            assert shown == {inner for inner in own if not inner.startswith("__")}
            assert names(methods["__new__"]) == list(
                inspect.signature(getattr(team, name)).parameters
            )


def test_class_and_enum_constants_go_over_to_python():
    """Public class and enum constants become Python class attributes; private ones stay hidden."""
    module = build_extension("class_consts", to_rust(TEAM.parent / "class_consts" / "main.crn"))
    shop = module.Shop("corner")
    assert module.Shop.LIMIT == 10 and shop.LIMIT == 10
    assert module.Shop.default_port == 8080
    assert module.Shop.PREFIX == "shop:" and module.Shop.MAGIC == b"SH"
    assert module.Shop.TAGS == ["a", "b"] and shop.tag_count() == 2
    assert not hasattr(module.Shop, "_SECRET")

    assert module.Color.LIMIT == 3 and module.Color.NAMES == ["red", "green", "blue"]
    assert module.Color.Red.LIMIT == 3 and module.Color.Red != module.Color.Green
    assert not hasattr(module.Color, "_HIDDEN")
    assert module.capped(20) == 10 and module.capped(4) == 4


def test_static_and_class_methods_go_over_to_python():
    """Public @staticmethod and @classmethod export to Python; private ones stay hidden."""
    module = build_extension(
        "static_class_methods", to_rust(TEAM.parent / "static_class_methods" / "main.crn")
    )
    ann = module.User.parse("user:ann")
    assert ann.name == "ann"
    assert ann.parse("custom:bob", prefix="custom:").name == "bob"
    assert module.User.is_valid("ok") and not module.User.is_valid("a:b")
    assert ann.is_valid("ok")
    assert not hasattr(module.User, "_helper")
    assert module.User.checked("eve").name == "eve"
    refused(lambda: module.User.checked("a:b"), module.BadUser)

    assert module.Color.is_bright(200) and not module.Color.is_bright(10)
    assert module.Color.primary() == module.Color.Red
    assert module.Color.gray(7) == module.Color.Rgb(7, 7, 7)
