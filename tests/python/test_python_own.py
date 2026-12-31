"""Python uses what an object owns where it stands, and puts its own objects there."""

import contextlib
import importlib.util
import io
import re
import runpy
import shutil
import sys
import threading
from collections.abc import Callable
from concurrent.futures import ThreadPoolExecutor
from functools import partial
from pathlib import Path
from types import ModuleType

import pytest
from as_python import as_python
from crates import TARGET, build_extension, cargo_build, to_rust

HERE = Path(__file__).parent / "owned"
PROJECT = Path(__file__).parents[1] / "projects" / "own_python"


def output(script: str, module: object) -> list[str]:
    """What a Python file writes when it finds a module as `m`."""
    written = io.StringIO()
    sys.modules["m"] = module
    try:
        with contextlib.redirect_stdout(written):
            runpy.run_path(str(HERE / script))
    finally:
        del sys.modules["m"]
    return written.getvalue().splitlines()


def test_python_sees_what_it_would_see_without_carnelian():
    source = HERE / "team.crn"
    plain = ModuleType("m")
    vars(plain).update(vars(as_python(source.read_text(encoding="utf-8"), HERE)))

    ours = output("team_use.py", build_extension("own_team", to_rust(source)))
    assert len(ours) > 40
    assert ours == output("team_use.py", plain)


def test_with_opens_and_closes_an_object_where_it_stands():
    module = build_extension("own_scopes", to_rust(HERE / "scopes.crn"))
    expected = (HERE / "scopes_expected.txt").read_text(encoding="utf-8")
    assert output("scopes_use.py", module) == expected.splitlines()


def test_with_stops_where_the_object_is_not_there_any_more():
    module = build_extension("own_scopes", to_rust(HERE / "scopes.crn"))
    box = module.Box(module.Tx("lead"), module.Old(), [module.Tx("a")], module.Kept(1))
    with pytest.raises(RuntimeError, match="moved what this stood for"), box.all[0]:
        box.all.clear()

    # It would keep itself, and what stands inside of another object has no pointer for that.
    with pytest.raises(TypeError, match="an object of its own is needed here"), box.kept:
        pass


def test_what_cannot_be_done_stops_and_changes_nothing():
    module = build_extension("own_stops", to_rust(HERE / "stops.crn"))
    lines = output("stops_use.py", module)
    # The message says the file as it was given to the compiler.
    lines = [re.sub(r"\S*stops\.crn:\d+", "stops.crn", line) for line in lines]
    expected = (HERE / "stops_expected.txt").read_text(encoding="utf-8")
    assert lines == re.sub(r"stops\.crn:\d+", "stops.crn", expected).splitlines()


def test_two_threads_give_the_same_object_and_one_of_them_does():
    module = build_extension("own_stops", to_rust(HERE / "stops.crn"))
    start = threading.Barrier(2)
    before = sys.getswitchinterval()

    def tried(call: Callable[[], object]) -> bool:
        start.wait()
        try:
            call()
        except (TypeError, RuntimeError):
            return False
        return True

    sys.setswitchinterval(1e-6)
    try:
        with ThreadPoolExecutor(max_workers=2) as pool:
            for _ in range(500):
                team = module.Team(module.P(0), module.Gem(1))
                one, other = module.P(1), module.P(2)
                given = pool.submit(tried, partial(module.take_all, [other, one], {}))
                put = pool.submit(tried, partial(team.all.append, one))
                assert given.result() != put.result()

                # Nothing of what was refused has moved.
                if put.result():
                    assert (one.hp, other.hp, len(team.all)) == (1, 2, 2)
                else:
                    assert len(team.all) == 1
    finally:
        sys.setswitchinterval(before)


@pytest.fixture(scope="module")
def files() -> ModuleType:
    """A project whose class is in one file, and what has it as its own in another one."""
    target = cargo_build(PROJECT, "--features", "python")
    names = {"nt": ("own_python.dll", ".pyd")}
    library, suffix = names.get(
        sys.platform.replace("win32", "nt"), ("libown_python.so", ".abi3.so")
    )
    place = TARGET / "own_python_module" / f"own_python{suffix}"
    place.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(target / library, place)

    spec = importlib.util.spec_from_file_location("own_python", place)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def test_files_share_what_stands_somewhere(files: ModuleType):
    ann, bob = files.named("Ann"), files.Player("Bob", 5)
    team = files.Team(ann, [bob])
    files.heal(team.lead)
    files.heal(bob, 2)
    files.heal_all(team)
    team.all[0].hit(1)
    assert (ann.hp, team.lead.hp, bob.hp, team.all[0].hp) == (11, 11, 7, 7)

    assert files.largest(team.all) == 7 == files.largest([files.Player("Eve", 7)])
    assert files.keep(files.Player("Eve", 3))[0].hp == 3
    with pytest.raises(TypeError, match="an object of its own is needed here"):
        files.keep(bob)

    files.drop_first(team)
    with pytest.raises(RuntimeError, match=r"healing\.crn:19 moved what this stood for"):
        bob.hit(1)


def test_a_list_of_one_file_goes_to_another(files: ModuleType):
    made = files.only(files.Player("Ann"))
    team = files.Team(files.Player("Bob"), made)
    made[0].hp = 3
    made.append(files.Player("Eve", 9))
    assert [one.hp for one in team.all] == [3, 9]
    team.by["a"] = files.Player("Dan", 1)
    files.heal(team.by["a"])
    assert team.by["a"].hp == 2


def test_the_list_of_an_object_is_a_list_for_python(files: ModuleType):
    from_abc = importlib.import_module("collections.abc")
    team = files.Team(files.Player("Ann"))
    assert isinstance(team.all, from_abc.MutableSequence)
    assert isinstance(team.by, from_abc.MutableMapping)
