"""The tests of the modules themselves, and what the document says about them."""

import re
import sys
from pathlib import Path

import pytest
from programs import LIBRARY, ROOT, TESTS, run


@pytest.mark.parametrize("program", sorted(TESTS.glob("*.crn")), ids=lambda one: one.stem)
def test_a_module_passes_its_own_tests(program: Path):
    code, _, why = run(
        program,
        given=b"Ann\r\n\r\nx\r\ny\rz",
        CARNELIAN_HAS_INPUT="yes",
        CARNELIAN_PYTHON=sys.executable,
    )
    assert code == 0, why


def test_the_document_tells_of_every_name():
    text = (ROOT / "docs" / "library" / "README.md").read_text(encoding="utf-8")
    parts = dict(re.findall(r"^### `(std\.\w+)`\n(.*?)(?=^##|\Z)", text, re.MULTILINE | re.DOTALL))
    modules = [file for file in LIBRARY.rglob("*.crn") if TESTS not in file.parents]
    assert len(modules) == 31

    for file in modules:
        source = file.read_text(encoding="utf-8")
        names = re.findall(r"^(?:def|class|enum) ([A-Za-z]\w*)", source, re.MULTILINE)
        names += re.findall(r"^([A-Z]\w*) = ", source, re.MULTILINE)
        part = parts.pop(f"std.{file.stem}", None) or parts[f"std.{file.parent.name}"]
        missing = [name for name in names if not re.search(rf"`[^`\n]*\b{name}\b[^`\n]*`", part)]
        assert names and not missing, f"{file.stem}: {missing}"
    assert list(parts) == ["std.encoding"]


def test_variable_or_keeps_an_empty_value(folder: Path):
    """A set but empty variable is different from one that is absent."""
    program = folder / "environment.crn"
    text = """from std.env import variable_or


def main():
    print(variable_or("CARNELIAN_TEST_EMPTY", "fallback"))
"""
    program.write_text(text, encoding="utf-8")
    assert run(program, CARNELIAN_TEST_EMPTY="")[:2] == (0, "\n")
    assert run(program, CARNELIAN_TEST_EMPTY="yes")[:2] == (0, "yes\n")


def test_only_an_omitted_argument_list_reads_the_command_line(folder: Path):
    """Checks that an explicit empty list ignores real command-line arguments."""
    program = folder / "flags.crn"
    text = """from std.cli import Parser


def main():
    parser = Parser("flags")
    parser.flag("quiet")
    print((parser.parse() or stop).flag("quiet"), (parser.parse([]) or stop).flag("quiet"))
"""
    program.write_text(text, encoding="utf-8")
    assert run(program, "--quiet")[:2] == (0, "True False\n")
    code, _, why = run(program, "--unknown")
    assert code != 0 and "--unknown" in why


def test_a_program_gets_what_stands_behind_it(folder: Path):
    program = folder / "said.crn"
    text = "from std.env import args\n\n\ndef main():\n    print(args())\n"
    program.write_text(text, encoding="utf-8")
    assert run(program, "-x", "a b", "--help")[:2] == (0, "['-x', 'a b', '--help']\n")
    assert run(program)[:2] == (0, "[]\n")
