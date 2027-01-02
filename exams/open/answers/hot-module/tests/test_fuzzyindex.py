"""Public test suite for fuzzyindex."""

from __future__ import annotations

import pytest

from fuzzyindex import (
    DocumentError,
    DocumentRecord,
    MatchResult,
    QueryError,
    SearchApp,
    SearchEngine,
    format_report,
)


def _sample_app() -> SearchApp:
    app = SearchApp(synonyms={"js": "javascript", "py": "python"})
    app.index_many(
        [
            DocumentRecord(
                doc_id="doc-1",
                title="Python Concurrency Guide",
                body="Threads, processes, and task queues in Python applications.",
                category="guides",
                tags=("python", "backend"),
                boost=1.0,
            ),
            DocumentRecord(
                doc_id="doc-2",
                title="JavaScript Event Loop",
                body="Understanding callbacks, promises, and browser rendering frames.",
                category="guides",
                tags=("javascript", "frontend"),
                boost=1.0,
            ),
            DocumentRecord(
                doc_id="doc-3",
                title="Fast Text Search Indexing",
                body="Inverted indexes and edit distance make fuzzy search practical.",
                category="architecture",
                tags=("search", "backend"),
                boost=1.2,
            ),
            DocumentRecord(
                doc_id="doc-4",
                title="Database Migration Checklist",
                body="Zero-downtime schema migrations for relational databases.",
                category="ops",
                tags=("database", "backend"),
                boost=1.0,
            ),
        ]
    )
    return app


def test_exact_search_and_title_boost() -> None:
    app = _sample_app()
    report = app.run_query("search indexing", max_edits=0)
    assert len(report.hits) == 1
    hit = report.hits[0]
    assert hit.doc_id == "doc-3"
    assert hit.exact_hits == 2
    assert hit.fuzzy_hits == 0
    assert hit.matched_terms == ("indexing", "search")


def test_fuzzy_typo_matching() -> None:
    app = _sample_app()
    report = app.run_query("pyhton concurency", max_edits=2)
    assert len(report.hits) >= 1
    assert report.hits[0].doc_id == "doc-1"
    assert report.hits[0].fuzzy_hits >= 1


def test_synonym_expansion() -> None:
    app = _sample_app()
    report = app.run_query("js promises", max_edits=0)
    assert len(report.hits) == 1
    assert report.hits[0].doc_id == "doc-2"
    assert "javascript" in report.hits[0].matched_terms


def test_tag_filtering() -> None:
    app = _sample_app()
    report = app.run_query("guide", required_tags=["backend"], max_edits=0)
    assert [h.doc_id for h in report.hits] == ["doc-1"]

    none_report = app.run_query("guide", required_tags=["backend", "frontend"], max_edits=0)
    assert none_report.hits == ()


def test_suggestions_and_report_formatting() -> None:
    app = _sample_app()
    suggestions = app.engine.suggest("migrat", limit=3, max_edits=1)
    assert "migration" in suggestions
    assert "migrations" in suggestions

    report = app.run_query("unknownword", max_edits=0, include_suggestions=True)
    text = format_report(report)
    assert "Query: 'unknownword'" in text


def test_remove_document_updates_counts() -> None:
    app = _sample_app()
    assert app.stats()["docs"] == 4
    assert app.delete_record("doc-4") is True
    assert app.delete_record("doc-4") is False
    assert app.stats()["docs"] == 3
    report = app.run_query("migrations", max_edits=0)
    assert report.hits == ()


def test_validation_errors() -> None:
    engine = SearchEngine()
    engine.add_document("d1", "Hello World", "Sample body")

    with pytest.raises(DocumentError):
        engine.add_document("d1", "Duplicate", "Body")

    with pytest.raises(DocumentError):
        engine.add_document("", "Empty ID", "Body")

    with pytest.raises(QueryError):
        engine.search("   ")

    with pytest.raises(QueryError):
        engine.search("hello", limit=0)

    with pytest.raises(QueryError):
        engine.suggest("", limit=5)


def test_match_result_attributes() -> None:
    engine = SearchEngine()
    engine.add_document("d1", "Alpha Beta", "Gamma delta")
    hits = engine.search("alpha")
    assert len(hits) == 1
    hit = hits[0]
    assert isinstance(hit, MatchResult)
    assert hit.doc_id == "d1"
    assert hit.score > 0.0
    assert hit.matched_terms == ["alpha"]
    assert hit.exact_hits == 1
    assert hit.fuzzy_hits == 0
