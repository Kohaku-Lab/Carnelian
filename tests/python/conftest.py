"""Test programs whose absolute source paths are part of their build cache keys."""

import json
import os
import shutil
from collections import Counter
from collections.abc import Iterator
from itertools import count
from pathlib import Path

import pytest
from crates import TARGET

# The seconds of each slow test on a machine of CI, to share them out. Another one counts as quick.
SECONDS = Path(__file__).with_name("seconds.json")
QUICK = 0.3

# A test this long compiles crates. Its few cases need the same ones, so one process takes them all.
LONG = 60.0
FEW = 3


def unit(item: pytest.Item) -> str:
    """What stays together: tests that share something built for a file, or the cases of one."""
    file = item.path.relative_to(Path(__file__).parent).as_posix()
    here = item.path.parent
    shared = [
        name
        for name, found in item._fixtureinfo.name2fixturedefs.items()
        if found[-1].scope != "function"
        and here in Path(found[-1].func.__code__.co_filename).parents
    ]
    return f"{file}@{'+'.join(sorted(shared))}" if shared else f"{file}::{item.originalname}"


def shares(units: dict[str, float], count: int) -> list[set[str]]:
    """The units for each machine: from the longest one on, each goes to who has least so far."""
    parts: list[set[str]] = [set() for _ in range(count)]
    loads = [0.0] * count
    for name in sorted(units, key=lambda one: (-units[one], one)):
        least = loads.index(min(loads))
        parts[least].add(name)
        loads[least] += units[name]
    return parts


@pytest.hookimpl(tryfirst=True)
def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]):
    """Keeps the part of this machine when `CARNELIAN_PART` is `2/4`, and everything without it."""
    names = [unit(item) for item in items]
    cases = Counter(names)
    known = json.loads(SECONDS.read_text(encoding="utf-8"))
    for item, name in zip(items, names, strict=True):
        long = known.get(name, QUICK) >= LONG and 1 < cases[name] <= FEW
        if "@" in name or long:
            item.add_marker(pytest.mark.xdist_group(name))

    part = os.environ.get("CARNELIAN_PART")
    if not part:
        return
    tests: dict[str, dict[str, float]] = {}
    for item, name in zip(items, names, strict=True):
        test = f"{name.partition('::')[0].partition('@')[0]}::{item.originalname}"
        tests.setdefault(name, {})[test] = known.get(test, QUICK)

    number, count = map(int, part.split("/"))
    units = {name: sum(all_.values()) for name, all_ in tests.items()}
    mine = shares(units, count)[number - 1]
    # The longest ones begin first, so that none of them runs alone at the end.
    pairs = sorted(zip(items, names, strict=True), key=lambda pair: (-units[pair[1]], pair[1]))
    config.hook.pytest_deselected(items=[item for item, name in pairs if name not in mine])
    items[:] = [item for item, name in pairs if name in mine]


@pytest.fixture
def fixed_folder(request: pytest.FixtureRequest) -> Iterator[Path]:
    """Reuse a source path unless another run of the same test holds it."""
    for slot in count():
        folder = TARGET / "sources" / f"{request.node.name}-{slot}"
        try:
            folder.mkdir(parents=True)
        except FileExistsError:
            continue
        try:
            yield folder
        finally:
            shutil.rmtree(folder)
        return
