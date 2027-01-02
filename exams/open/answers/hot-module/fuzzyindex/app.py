"""Application-level wrapper around SearchEngine (do not modify)."""

from __future__ import annotations

from collections import Counter

from .engine import MatchResult, QueryError, SearchEngine
from .models import DocumentRecord, RenderedHit, SearchReport, make_snippet

DEFAULT_STOPWORDS: list[str] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "for", "from",
    "in", "is", "it", "of", "on", "or", "that", "the", "to", "with",
]


class SearchApp:
    """High-level facade managing document metadata, queries, and reports."""

    def __init__(
        self,
        stopwords: list[str] | None = None,
        synonyms: dict[str, str] | None = None,
        min_token_len: int = 2,
        case_sensitive: bool = False,
    ) -> None:
        sw = list(DEFAULT_STOPWORDS) if stopwords is None else stopwords
        self._engine = SearchEngine(
            stopwords=sw,
            synonyms=synonyms,
            min_token_len=min_token_len,
            case_sensitive=case_sensitive,
        )
        self._records: dict[str, DocumentRecord] = {}

    @property
    def engine(self) -> SearchEngine:
        return self._engine

    def index_record(self, record: DocumentRecord) -> int:
        token_count = self._engine.add_document(
            doc_id=record.doc_id,
            title=record.title,
            body=record.body,
            tags=list(record.tags),
            boost=record.boost,
        )
        self._records[record.doc_id] = record
        return token_count

    def index_many(self, records: list[DocumentRecord]) -> int:
        return sum(self.index_record(rec) for rec in records)

    def delete_record(self, doc_id: str) -> bool:
        removed = self._engine.remove_document(doc_id)
        if removed:
            self._records.pop(doc_id, None)
        return removed

    def run_query(
        self,
        query: str,
        limit: int = 10,
        max_edits: int = 1,
        required_tags: list[str] | None = None,
        title_weight: float = 2.5,
        include_suggestions: bool = False,
    ) -> SearchReport:
        matches: list[MatchResult] = self._engine.search(
            query=query,
            limit=limit,
            max_edits=max_edits,
            required_tags=required_tags,
            title_weight=title_weight,
        )
        hits = tuple(
            RenderedHit(
                doc_id=m.doc_id,
                title=self._records[m.doc_id].title,
                category=self._records[m.doc_id].category,
                score=m.score,
                matched_terms=tuple(m.matched_terms),
                exact_hits=m.exact_hits,
                fuzzy_hits=m.fuzzy_hits,
                snippet=make_snippet(self._records[m.doc_id].body, m.matched_terms),
            )
            for m in matches
        )
        suggestions: tuple[str, ...] = ()
        if include_suggestions and not hits:
            pieces = query.strip().split()
            if pieces:
                try:
                    suggestions = tuple(self._engine.suggest(pieces[-1], limit=5, max_edits=max_edits))
                except QueryError:
                    suggestions = ()
        return SearchReport(
            query=query,
            total_docs=self._engine.doc_count(),
            hits=hits,
            suggestions=suggestions,
        )

    def category_breakdown(self, report: SearchReport) -> dict[str, int]:
        counts: Counter[str] = Counter(hit.category for hit in report.hits)
        return dict(sorted(counts.items()))

    def stats(self) -> dict[str, int]:
        return {
            "docs": self._engine.doc_count(),
            "vocab": self._engine.vocab_size(),
            "tags": len(self._engine.tag_counts()),
        }


def format_report(report: SearchReport) -> str:
    """Format a SearchReport into a human-readable multi-line string."""
    lines = [f"Query: {report.query!r} ({len(report.hits)} hits / {report.total_docs} docs)"]
    for idx, hit in enumerate(report.hits, start=1):
        terms = ", ".join(hit.matched_terms)
        lines.append(
            f"  {idx}. [{hit.doc_id}] {hit.title} ({hit.category}) "
            f"score={hit.score:.4f} exact={hit.exact_hits} fuzzy={hit.fuzzy_hits} [{terms}]"
        )
        lines.append(f"     {hit.snippet}")
    if report.suggestions:
        lines.append("Suggestions: " + ", ".join(report.suggestions))
    return "\n".join(lines)
