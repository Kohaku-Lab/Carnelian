# Made by Carnelian. Change the `.crn` files, and run `carnelian stubs`.
from collections.abc import Sequence

class QueryError(Exception):
    """A line or a part of a query that nobody understands."""
    text: str

class Level:
    """How much a line of a log matters."""
    Debug: Level
    Info: Level
    Warn: Level
    Error: Level
    def __eq__(self, other: object) -> bool: ...
    def __hash__(self) -> int: ...

class LogEntry:
    """A line of a log, such as `WARN|db|slow query`."""
    level: Level
    service: str
    message: str
    def __new__(cls, level: Level, service: str, message: str) -> LogEntry: ...
    def __eq__(self, other: object) -> bool: ...

class MatchResult:
    """An entry that was found, and where: from which character of its message up to which."""
    entry: LogEntry
    score: int
    @property
    def spans(self) -> Sequence[tuple[int, int]]: ...
    @spans.setter
    def spans(self, value: Sequence[tuple[int, int]]) -> None: ...
    def __new__(cls, entry: LogEntry, score: int, spans: Sequence[tuple[int, int]]) -> MatchResult: ...
    def __eq__(self, other: object) -> bool: ...

def parse(line: str) -> LogEntry:
    """The parts of a line. Its message may have a `|` of its own."""

def fuzzy_match(entry: LogEntry, word: str) -> MatchResult | None:
    """The entry with the letters of `word` in their order, or None if its message lacks one."""

def query(lines: Sequence[str], wanted: str) -> list[MatchResult]:
    """The lines that have everything in `wanted`, and the best of them first.

    `level=warn` and `service=db` choose lines, `regex=...` searches, and other words are fuzzy.
    """

def to_json(results: Sequence[MatchResult]) -> str:
    """Structured matches and service counts as JSON for Rust and Python callers."""
