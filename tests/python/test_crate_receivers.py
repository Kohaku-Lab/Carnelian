"""Methods of crates that change what they are called on, and give it or a part of it back."""

from pathlib import Path

import pytest
from test_run import run

FIVE = """from rust.csv import ReaderBuilder
from rust.regex import RegexBuilder
from rust.reqwest import Method, Request, Url
from rust.tokio.process import Command
from rust.uuid import Builder, Variant, Version


def loud(mutable of: RegexBuilder):
    of.case_insensitive(True).multi_line(True)


def without_heading(mutable of: ReaderBuilder):
    of.has_headers(False)


def asked(mutable of: Command, word: str):
    of.arg(word)


def waiting(mutable of: Request):
    _ = of.headers_mut()


def random(mutable of: Builder):
    of.set_variant(Variant.RFC4122).set_version(Version.Random)


async def main():
    words = RegexBuilder("^tea")
    loud(words)
    print((words.build() or stop).is_match("milk\\nTEA"))

    table = ReaderBuilder()
    without_heading(table)
    reader = table.from_path("items.csv") or stop
    for row in reader.records() or stop:
        item = row.get(0)
        assert item is not None
        print(item)

    command = Command("cargo")
    asked(command, "--version")
    done = await command.output() or stop
    print(done.status.success())

    request = Request(Method.GET, Url.parse("http://localhost/") or stop)
    waiting(request)
    print(request.url())

    name = Builder.nil()
    random(name)
    print(name.as_uuid())
"""

SAID = ["True", "name", "tea", "True", "http://localhost/", "00000000-0000-4000-8000-000000000000"]

PLACES = """from rust.regex import RegexBuilder


class Search:
    how: RegexBuilder

    def loud(mutable self):
        self.how.case_insensitive(True)


def matches(of: RegexBuilder) -> bool:
    return (of.build() or stop).is_match("TEA")


def often(mutable of: RegexBuilder, ways: list[bool]):
    for way in ways:
        of.case_insensitive(way)


def every(mutable all: list[RegexBuilder]):
    for one in all:
        one.case_insensitive(True)


def both(mutable of: RegexBuilder, mutable other: RegexBuilder):
    of.case_insensitive(True)
    other.case_insensitive(False)


def main():
    search = Search(RegexBuilder("tea"))
    search.loud()
    print(matches(search.how))

    one = RegexBuilder("tea")
    often(one, [False, True])
    print(matches(one))
    both(one, one)
    print(matches(one))

    all = [one, RegexBuilder("tea")]
    every(all)
    print([matches(one) for one in all], matches(one))
"""


@pytest.mark.parametrize("plain", ["", "all"])
def test_a_shared_receiver_changes(tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plain: str):
    """What a parameter stands for is open to changes while one of its methods runs."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)
    monkeypatch.chdir(tmp_path)
    (tmp_path / "items.csv").write_text("name\ntea\n", encoding="utf-8")

    code, said, wrong = run(tmp_path, FIVE)
    assert code == 0, wrong
    assert said.splitlines() == SAID


@pytest.mark.parametrize("plain", ["", "all"])
def test_a_receiver_changes_wherever_it_is(
    tmp_path: Path, monkeypatch: pytest.MonkeyPatch, plain: str
):
    """In a field, in a list, in every round of a loop, and under two names."""
    monkeypatch.setenv("CARNELIAN_PLAIN", plain)

    code, said, wrong = run(tmp_path, PLACES)
    assert code == 0, wrong
    assert said.splitlines() == ["True", "True", "False", "[True, True] True"]
