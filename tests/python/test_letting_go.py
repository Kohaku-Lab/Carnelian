"""What was at a place is let go when the place can be used again, as in Python."""

import os
import shutil
from pathlib import Path

import pytest
from crates import TARGET
from test_projects import copy, run

WAYS = {
    "bells.pop(0)": True,
    "bells.pop()": True,
    'bells.pop("a")': True,
    "door.bell = bell": False,
    "door.spare = None": False,
    "bells[0] = bell": False,
    'bells["a"] = bell': False,
    "bells[0:1] = other": False,
    "bells[:] = [bells[1]]": False,
    'del bells["a"]': False,
    "del bells[0:1]": False,
    "bells.clear(), list": False,
    "bells.clear(), dict": False,
    "bells.update(other)": False,
}
BUG = pytest.mark.xfail(strict=True, reason="BUG: a step has to name the old value before it")

pytestmark = pytest.mark.skipif(
    os.getenv("CARNELIAN_STEPS") != "1", reason="objects are pointers only when made from steps"
)


@pytest.fixture(scope="module")
def seen() -> dict[str, str]:
    """For each way, how often a bell rang and how often it could look at what it was in."""
    folder: Path = TARGET / "projects" / "letting_go"
    shutil.rmtree(folder, ignore_errors=True)
    folder.mkdir(parents=True)

    ran = run("cargo", "run", "--quiet", at=copy("letting_go", folder))
    assert ran.returncode == 0, ran.stderr
    lines = dict(line.split("\t") for line in ran.stdout.splitlines())
    assert lines.keys() == WAYS.keys()
    return lines


@pytest.mark.parametrize(
    "way", [pytest.param(way, marks=() if is_right else BUG) for way, is_right in WAYS.items()]
)
def test_the_old_value_can_use_what_it_was_in(seen: dict[str, str], way: str):
    """Each bell rings once, and looks at the list, the dict or the object that it was in."""
    rang, looked = seen[way].split()
    assert int(rang) > 0
    assert looked == rang
