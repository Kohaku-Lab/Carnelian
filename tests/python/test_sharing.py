"""What is seen from two sides is refused, and what only looks like it does as in Python."""

import re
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


@pytest.fixture(scope="module")
def messages() -> dict[str, str]:
    """What the compiler says about each program that it has to refuse."""
    files = {f"p{at}.crn": name for at, name in enumerate(REFUSED)}
    with tempfile.TemporaryDirectory() as folder:
        for file, name in files.items():
            (Path(folder) / file).write_text(REFUSED[name], encoding="utf-8")
        command = [sys.executable, "-m", "carnelian", "check", *files]
        said = subprocess.run(command, cwd=folder, capture_output=True, encoding="utf-8").stderr

    # Each message begins with its file.
    found = dict.fromkeys(REFUSED, "")
    for message in re.split(r"^(?=p\d+\.crn:)", said, flags=re.MULTILINE)[1:]:
        found[files[message.partition(":")[0]]] += message
    return found


@pytest.mark.parametrize("name", REFUSED)
def test_what_two_sides_would_see_is_refused(name: str, messages: dict[str, str]):
    assert messages[name], "it is let through"
    assert re.search(r"^ += ", messages[name], re.MULTILINE), "it offers no repair"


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
