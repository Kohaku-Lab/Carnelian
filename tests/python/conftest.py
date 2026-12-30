"""Test programs whose absolute source paths are part of their build cache keys."""

import shutil
from collections.abc import Iterator
from itertools import count
from pathlib import Path

import pytest
from crates import TARGET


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
