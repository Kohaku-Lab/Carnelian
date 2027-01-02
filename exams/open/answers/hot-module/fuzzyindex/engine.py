"""Python signatures and value objects for the compiled fuzzy index."""

from __future__ import annotations

import carnelian

carnelian.allow_imports()
from ._index import DocumentError, QueryError, make_index  # noqa: E402

__all__ = ["DocumentError", "QueryError", "MatchResult", "SearchEngine"]


class MatchResult:
    """Single ranked document hit returned by SearchEngine.search."""

    def __init__(
        self,
        doc_id: str,
        score: float,
        matched_terms: list[str],
        exact_hits: int,
        fuzzy_hits: int,
    ) -> None:
        self.doc_id = doc_id
        self.score = score
        self.matched_terms = list(matched_terms)
        self.exact_hits = exact_hits
        self.fuzzy_hits = fuzzy_hits

    def __repr__(self) -> str:
        return (
            f"MatchResult(doc_id={self.doc_id!r}, score={self.score:.4f}, "
            f"matched_terms={self.matched_terms!r}, exact_hits={self.exact_hits}, "
            f"fuzzy_hits={self.fuzzy_hits})"
        )


class SearchEngine:
    """In-memory inverted index with TF-IDF ranking and Levenshtein fuzzy search."""

    def __init__(
        self,
        stopwords: list[str] | None = None,
        synonyms: dict[str, str] | None = None,
        min_token_len: int = 2,
        case_sensitive: bool = False,
    ) -> None:
        self._index = make_index(
            stopwords or [], synonyms or {}, min_token_len, case_sensitive
        )

    def add_document(
        self,
        doc_id: str,
        title: str,
        body: str,
        tags: list[str] | None = None,
        boost: float = 1.0,
    ) -> int:
        return self._index.add_document(doc_id or "", title, body, tags or [], boost)

    def remove_document(self, doc_id: str) -> bool:
        return self._index.remove_document(doc_id)

    def doc_count(self) -> int:
        return self._index.doc_count()

    def vocab_size(self) -> int:
        return self._index.vocab_size()

    def term_doc_frequencies(self) -> dict[str, int]:
        return self._index.term_doc_frequencies()

    def tag_counts(self) -> dict[str, int]:
        return self._index.tag_counts()

    def search(
        self,
        query: str,
        limit: int = 10,
        max_edits: int = 1,
        required_tags: list[str] | None = None,
        title_weight: float = 2.5,
    ) -> list[MatchResult]:
        rows = self._index.search(
            query or "", limit, max_edits, required_tags or [], title_weight
        )
        return [MatchResult(*row) for row in rows]

    def suggest(self, prefix: str, limit: int = 5, max_edits: int = 1) -> list[str]:
        return self._index.suggest(prefix or "", limit, max_edits)
