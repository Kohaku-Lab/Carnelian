"""fuzzyindex: lightweight in-memory fuzzy full-text search package."""

from .app import SearchApp, format_report
from .engine import DocumentError, MatchResult, QueryError, SearchEngine
from .models import DocumentRecord, SearchReport

__all__ = [
    "DocumentError",
    "DocumentRecord",
    "MatchResult",
    "QueryError",
    "SearchApp",
    "SearchEngine",
    "SearchReport",
    "format_report",
]
