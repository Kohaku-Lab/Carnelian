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

# The seconds of each file on a machine of CI, to share them out evenly. A new one counts as usual.
SECONDS = Path(__file__).with_name("seconds.json")


def shares(files: Counter[str], count: int) -> list[set[str]]:
    """The files for each machine: from the longest one on, each goes to who has least so far."""
    known = json.loads(SECONDS.read_text(encoding="utf-8"))
    usual = sum(known.values()) / len(known) if known else 1.0
    parts: list[set[str]] = [set() for _ in range(count)]
    loads = [0.0] * count
    for name in sorted(files, key=lambda one: (-known.get(one, usual), one)):
        least = loads.index(min(loads))
        parts[least].add(name)
        loads[least] += known.get(name, usual)
    return parts


def pytest_collection_modifyitems(config: pytest.Config, items: list[pytest.Item]):
    """Keeps the part of this machine when `CARNELIAN_PART` is `2/4`, and everything without it."""
    part = os.environ.get("CARNELIAN_PART")
    if part:
        number, count = map(int, part.split("/"))
        here = Path(__file__).parent
        names = [item.path.relative_to(here).as_posix() for item in items]
        mine = shares(Counter(names), count)[number - 1]
        pairs = list(zip(items, names, strict=True))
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
