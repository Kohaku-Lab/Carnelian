"""What is marked `@python`, used from Python."""

import ast
import copy
import inspect
import json
import subprocess
import sys
import tempfile
from collections.abc import Callable
from pathlib import Path
from types import ModuleType

import pytest
from crates import build_extension, to_rust

TEAM = Path(__file__).resolve().parents[1] / "corpus" / "python" / "team"


@pytest.fixture(scope="module")
def team() -> ModuleType:
    return build_extension("team", to_rust(TEAM / "main.crn"))


def refused(call: Callable[[], object], error: type[Exception]) -> Exception:
    """The error that a call raises."""
    with pytest.raises(error) as raised:
        call()
    return raised.value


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

    # What an object holds comes as a copy.
    assert "`list(...)`" in str(refused(lambda: ann.tags.append("y"), TypeError))
    assert "`dict(...)`" in str(refused(lambda: group.points.update(b=2), TypeError))
    assert "`copy.copy(...)`" in str(refused(lambda: group.lead.rename("x"), TypeError))
    refused(lambda: setattr(group.members[0], "score", 1), TypeError)
    refused(lambda: team.promote(3), TypeError)

    # So does what a function gives back of its arguments.
    refused(lambda: setattr(team.best([ann, bob]), "score", 1), TypeError)
    refused(lambda: setattr(team.by_name([ann])["ann"], "score", 1), TypeError)
    strong = team.strong([ann, bob])
    refused(lambda: setattr(strong[0], "score", 1), TypeError)
    strong.append(ann)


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


def test_wrong_arguments_are_type_errors(team: ModuleType):
    refused(lambda: team.top_names([3]), TypeError)
    refused(lambda: team.halves("12"), TypeError)
    refused(lambda: team.User(2, 3), TypeError)
    refused(lambda: team.User("a", 1, bad=2), TypeError)
    refused(lambda: team.put([1], 2**63), OverflowError)
    assert team.halves([1, 2.5]) == [0.5, 1.25]


def names(function: ast.FunctionDef) -> list[str]:
    """The parameters of a function in the stub, without the object of a method."""
    return [one.arg for one in function.args.args if one.arg not in ("self", "cls")]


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
