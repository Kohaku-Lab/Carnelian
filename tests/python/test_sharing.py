"""What is seen from two sides is refused, and what only looks like it does as in Python."""

import contextlib
import io
import os
import re
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, to_rust
from sharing_programs import ACCEPTED, REFUSED

STEPS = os.getenv("CARNELIAN_STEPS") == "1"

# By the steps an object is one and the same for everybody, so these have a mistake of their own.
WRONG = {
    "popping the new row exposes the shared row again": "say so in the first line: mutable base",
    "the first row is not the new last row": "say so in the first line: mutable base",
    "a loop takes a name that is needed": "use another name: for one in",
    "functions that take what they are given": "give it a new value first",
    "a trait changes what it was given before": "say so in the first line: mutable first",
}
ARGS = {
    "base: list[list[int]]": ["[[1], [2]]"],
    "i: int": ["0", "1"],
    "reset: bool": ["True", "False"],
}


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


@pytest.mark.skipif(STEPS, reason="everybody has the same object")
@pytest.mark.parametrize("name", REFUSED)
def test_what_two_sides_would_see_is_refused(name: str, messages: dict[str, str]):
    assert messages[name], "it is let through"
    assert re.search(r"^ += ", messages[name], re.MULTILINE), "it offers no repair"


@pytest.mark.skipif(STEPS, reason="these run with the others")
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


def with_main(text: str) -> str:
    """A program that writes what `run` gives, for each value of its parameter."""
    params = re.search(r"^def run\((.*)\)", text, re.MULTILINE)[1]
    calls = [f"    print(run({value}))" for value in ARGS.get(params, [""])]
    return "\n".join([text, "", "def main():", *calls, ""])


@pytest.mark.skipif(not STEPS, reason="only by the steps")
def test_two_sides_see_the_same_as_in_python():
    both = {**REFUSED, **ACCEPTED}
    texts = [with_main(text) for name, text in both.items() if name not in WRONG]
    use = "\nfn main() {\n    made::main();\n}\n"
    programs = {
        f"s{at}": f"#[allow(dead_code)]\nmod made {{\n{to_rust(written(text))}}}\n{use}"
        for at, text in enumerate(texts)
    }

    for (name, binary), text in zip(build("sharing-steps", programs).items(), texts, strict=True):
        ran = subprocess.run([binary], capture_output=True, encoding="utf-8", check=False)
        assert ran.returncode == 0, f"{name}: {ran.stderr}{text}"
        said = io.StringIO()
        with contextlib.redirect_stdout(said):
            as_python(text).main()
        assert ran.stdout.splitlines() == said.getvalue().splitlines(), text


@pytest.mark.skipif(not STEPS, reason="only by the steps")
@pytest.mark.parametrize("name", WRONG)
def test_a_mistake_is_one_by_the_steps_too(name: str):
    source = written({**REFUSED, **ACCEPTED}[name])
    command = [sys.executable, "-m", "carnelian", "check", str(source)]
    ran = subprocess.run(command, capture_output=True, encoding="utf-8", check=False)
    assert ran.returncode != 0
    assert WRONG[name] in ran.stderr
