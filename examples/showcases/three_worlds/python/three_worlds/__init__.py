"""A log query engine, compiled from Carnelian."""

from three_worlds._rs import (
    Level,
    LogEntry,
    MatchResult,
    QueryError,
    fuzzy_match,
    parse,
    query,
    to_json,
)

__all__ = [
    "Level",
    "LogEntry",
    "MatchResult",
    "QueryError",
    "fuzzy_match",
    "parse",
    "query",
    "to_json",
]
