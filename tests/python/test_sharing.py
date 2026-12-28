"""What is seen from two sides is refused, and what only looks like it does as in Python."""

import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, to_rust
from sharing_programs import ACCEPTED, REFUSED


def written(text: str) -> Path:
    """A file with a program."""
    folder = Path(tempfile.gettempdir()) / "carnelian-sharing"
    folder.mkdir(exist_ok=True)
    source = folder / "main.crn"
    source.write_text(text, encoding="utf-8")
    return source


@pytest.mark.parametrize("name", REFUSED)
def test_what_two_sides_would_see_is_refused(name: str):
    command = [sys.executable, "-m", "carnelian", "check", str(written(REFUSED[name]))]
    said = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)

    assert said.returncode != 0, "it is let through"
    assert "\n   = " in said.stderr or "\n  = " in said.stderr, "it offers no repair"


def test_ordinary_programs_do_the_same_as_in_python():
    names = {f"p{at}": text for at, text in enumerate(ACCEPTED.values())}
    use = '\nfn main() {\n    println!("{}", made::run());\n}\n'
    programs = {
        name: f"#[allow(dead_code)]\nmod made {{\n{to_rust(written(text))}}}\n{use}"
        for name, text in names.items()
    }

    for name, binary in build("sharing", programs).items():
        ran = subprocess.run([binary], capture_output=True, encoding="utf-8", check=False)
        assert ran.returncode == 0, ran.stderr
        assert ran.stdout.strip() == str(as_python(names[name]).run()), names[name]
