"""Programs in `tests/corpus/both`: Python and the Rust of each print the same."""

import asyncio
import contextlib
import inspect
import io
import subprocess
import sys
import tempfile
from pathlib import Path

import pytest
from as_python import as_python
from crates import build, build_group, standalone, to_rust

BOTH = Path(__file__).resolve().parents[1] / "corpus" / "both"
PROGRAMS = sorted(BOTH.glob("*.crn"))

# An older Python prints something else here: the order in which `sort` compares, how a dataclass
# compares a field that is not equal to itself, and the text of `{a != b=}`.
SINCE_3_13 = {"asked_order", "same_object", "debug_texts"}


@pytest.fixture(scope="module")
def binary() -> Path:
    """All programs, each with an entry point that calls its `main`."""
    main = "\nfn main() {\n    made::main()\n}\n"
    programs = {
        program.stem: f"pub mod made {{\n{standalone(program)}}}\n{main}" for program in PROGRAMS
    }
    return build_group("both", programs)


QUESTIONS = """def main():
    print(input("Name: ") or stop)
    print(input() or stop)
    print(input() or stop)
    try:
        input()
    except IoError:
        print("done")
"""


def test_input_prompt_line_ends_and_eof():
    """Checks a prompt, an empty line, a final unterminated line and end of input."""
    with tempfile.TemporaryDirectory() as folder:
        source = Path(folder) / "questions.crn"
        source.write_text(QUESTIONS, encoding="utf-8")
        made = to_rust(source)

    rust = f"pub mod made {{\n{made}}}\nfn main() {{ made::main() }}\n"
    path = build("questions", {"questions": rust})["questions"]
    ran = subprocess.run([path], input=b"Ann\r\n\nlast", capture_output=True, check=True)
    assert ran.stdout.splitlines() == [b"Name: Ann", b"", b"last", b"done"]


@pytest.mark.parametrize("program", PROGRAMS, ids=lambda program: program.stem)
def test_python_and_rust_print_the_same(program: Path, binary: Path):
    if program.stem in SINCE_3_13 and sys.version_info < (3, 13):
        pytest.skip("Python prints this since 3.13")

    ran = subprocess.run([binary, program.stem], capture_output=True, encoding="utf-8")
    assert ran.returncode == 0, ran.stderr

    said = io.StringIO()
    with contextlib.redirect_stdout(said):
        result = as_python(program.read_text(encoding="utf-8")).main()
        if inspect.iscoroutine(result):
            asyncio.run(result)
    assert ran.stdout.splitlines() == said.getvalue().splitlines()
    assert ran.stdout
