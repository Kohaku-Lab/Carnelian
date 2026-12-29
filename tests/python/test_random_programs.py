"""What the compiler lets through does the same as in Python, whoever shares what.

There are two kinds: functions with everything that shares, and those that fill lists in loops
and put them away.

`CARNELIAN_SEED` and `CARNELIAN_COUNT` make other programs, and more of them.
"""

import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path
from random import Random
from types import ModuleType

import pytest
import random_batches
import random_programs
from as_python import as_python
from crates import build, to_rust
from random_head import HEAD

SEED = os.environ.get("CARNELIAN_SEED", "1")
COUNT = int(os.environ.get("CARNELIAN_COUNT", "600"))

MAIN = """
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for (name, function) in ALL {
        match std::panic::catch_unwind(function) {
            Ok(said) => println!("{name} {said}"),
            Err(_) => println!("{name} stops"),
        }
    }
}
"""


def refused(source: Path) -> set[int]:
    """The lines of a program that the compiler finds something wrong with."""
    command = [sys.executable, "-m", "carnelian", "check", str(source)]
    said = subprocess.run(command, capture_output=True, encoding="utf-8", check=False).stderr
    return {int(line) for line in re.findall(r"^\S.*?\.crn:(\d+):\d+: ", said, re.MULTILINE)}


def accepted(functions: dict[str, str], folder: Path) -> dict[str, str]:
    """Those of the functions that the compiler lets through."""
    source = folder / "all.crn"
    source.write_text("\n\n".join([HEAD.strip() + "\n", *functions.values()]), encoding="utf-8")
    wrong, line = refused(source), HEAD.strip().count("\n") + 1

    assert not [one for one in wrong if one <= line], "the head is refused"
    kept = {}
    for name, text in functions.items():
        start = line + 2
        line = start + text.count("\n")
        if not wrong.intersection(range(start, line + 1)):
            kept[name] = text
    return kept


def in_python(program: str, names: list[str]) -> list[str]:
    """What each function gives, when Python runs it."""
    functions = as_python(program)
    said = []
    for name in names:
        try:
            said.append(f"{name} {getattr(functions, name)()}")
        except (IndexError, KeyError):
            said.append(f"{name} stops")
    return said


@pytest.mark.parametrize("writer", [random_programs, random_batches])
def test_random_programs_do_the_same_as_in_python(writer: ModuleType):
    random = Random(SEED)
    functions = {f"f{at}": writer.function(f"f{at}", random) for at in range(COUNT)}

    folder = Path(tempfile.gettempdir()) / "carnelian-random"
    folder.mkdir(exist_ok=True)
    kept = accepted(functions, folder)
    assert len(kept) > COUNT * 0.2, f"only {len(kept)} of {COUNT} are let through"

    program = "\n\n".join([HEAD.strip() + "\n", *kept.values()])
    source = folder / "kept.crn"
    source.write_text(program, encoding="utf-8")
    pairs = ", ".join(f'("{name}", made::{name})' for name in kept)
    table = f"const ALL: [(&str, fn() -> String); {len(kept)}] = [{pairs}];"
    allow = "#[allow(dead_code, unused_assignments, unused_variables)]"
    rust = f"{allow}\nmod made {{\n{to_rust(source)}}}\n{table}\n{MAIN}"

    binary = build("random", {"random": rust})["random"]
    ran = subprocess.run([binary], capture_output=True, encoding="utf-8", check=False)
    assert ran.returncode == 0, ran.stderr

    for name, rust, python in zip(
        kept, ran.stdout.splitlines(), in_python(program, list(kept)), strict=True
    ):
        assert rust == python, kept[name]
