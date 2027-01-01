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


def test_the_documents_tell_of_every_name():
    pages = [page.read_text(encoding="utf-8") for page in (ROOT / "docs/library").glob("*.md")]
    section = re.compile(r"^## `(std\.\w+)`\n(.*?)(?=^## |\Z)", re.MULTILINE | re.DOTALL)
    parts = dict(found for page in pages for found in section.findall(page))
    modules = [file for file in LIBRARY.rglob("*.crn") if TESTS not in file.parents]
    assert len(modules) == 33

    for file in modules:
        source = file.read_text(encoding="utf-8")
        names = re.findall(r"^(?:def|class|enum) ([A-Za-z]\w*)", source, re.MULTILINE)
        names += re.findall(r"^([A-Z]\w*) = ", source, re.MULTILINE)
        part = parts.pop(f"std.{file.stem}", None) or parts[f"std.{file.parent.name}"]
        missing = [name for name in names if not re.search(rf"`[^`\n]*\b{name}\b[^`\n]*`", part)]
        assert names and not missing, f"{file.stem}: {missing}"
    assert list(parts) == ["std.encoding"]


def test_library_values_can_occur_twice_in_a_result(folder: Path):
    """Sharing endpoints is safe, and rebinding a parameter leaves the caller's date alone."""
    program = folder / "gaps.crn"
    text = """from std.datetime import DateTime
from std.decimal import Decimal
from std.time import Duration
from std.uuid import Uuid


class Gap:
    start: DateTime
    end: DateTime


def intervals(events: list[Gap], start: DateTime) -> list[Gap]:
    slots = []
    previous = start
    for event in events:
        if previous < event.start:
            slots.append(Gap(previous, event.start))
        previous = event.end
    return slots


def values(cost: Decimal, delay: Duration, name: Uuid) -> list[tuple[Decimal, Duration, Uuid]]:
    return [(cost, delay, name), (cost, delay, name)]


def later(mutable day: DateTime):
    day = day.replace(year=2025)
    print(day.year)


def main():
    first = DateTime(2024, 2, 1)
    middle = DateTime(2024, 2, 2)
    last = DateTime(2024, 2, 3)
    for slot in intervals([Gap(middle, middle), Gap(last, last)], first):
        print(slot.start.day, slot.end.day)
    later(first)
    print(first.year)
    pair = values(Decimal(3), Duration(1000), Uuid(b"1234567890123456"))
    print(pair[0][0], pair[1][1].whole_microseconds(), pair[0][2].hex())
    print(Decimal(), [Decimal("2.50")], [Uuid("550e8400e29b41d4a716446655440000")])
"""
    program.write_text(text, encoding="utf-8")
    code, said, why = run(program)
    assert code == 0, why
    assert said == (
        "1 2\n2 3\n2025\n2024\n3 1 31323334353637383930313233343536\n"
        "0 [Decimal('2.50')] [Uuid('550e8400-e29b-41d4-a716-446655440000')]\n"
    )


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
