"""Data models and snippet helper for fuzzyindex."""

from __future__ import annotations

from dataclasses import dataclass


@dataclass(frozen=True)
class DocumentRecord:
    doc_id: str
    title: str
    body: str
    category: str = "general"
    tags: tuple[str, ...] = ()
    boost: float = 1.0


@dataclass(frozen=True)
class RenderedHit:
    doc_id: str
    title: str
    category: str
    score: float
    matched_terms: tuple[str, ...]
    exact_hits: int
    fuzzy_hits: int
    snippet: str


@dataclass(frozen=True)
class SearchReport:
    query: str
    total_docs: int
    hits: tuple[RenderedHit, ...] = ()
    suggestions: tuple[str, ...] = ()


def make_snippet(body: str, matched_terms: list[str], max_len: int = 120) -> str:
    """Extract a short snippet around the first matched term in body."""
    cleaned = " ".join(body.split())
    if len(cleaned) <= max_len:
        return cleaned
    lowered = cleaned.lower()
    best_pos = -1
    for term in matched_terms:
        pos = lowered.find(term.lower())
        if pos != -1 and (best_pos == -1 or pos < best_pos):
            best_pos = pos
    if best_pos == -1:
        return cleaned[: max_len - 3].rstrip() + "..."
    start = max(0, best_pos - max_len // 3)
    end = min(len(cleaned), start + max_len)
    start = max(0, end - max_len)
    prefix = "..." if start > 0 else ""
    suffix = "..." if end < len(cleaned) else ""
    return f"{prefix}{cleaned[start:end].strip()}{suffix}"
