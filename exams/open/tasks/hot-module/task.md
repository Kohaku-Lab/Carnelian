# Task: Speed Up the `fuzzyindex` Search Engine Module

We have a small pure-Python in-memory fuzzy search package in `given/` called `fuzzyindex`. It indexes short documents, applies synonym expansion and stopword filtering, supports tag filters, and ranks exact and Levenshtein fuzzy matches with TF-IDF scoring.

Profiling shows almost all runtime is spent inside `fuzzyindex/engine.py`. Your job is to replace that bottleneck module with a fast compiled implementation that Python imports seamlessly, without touching any of the surrounding Python files.

## What You Are Given

- `fuzzyindex/__init__.py`, `fuzzyindex/models.py`, `fuzzyindex/app.py`: outer application layer (**do not modify**).
- `fuzzyindex/engine.py`: the pure-Python reference implementation of the bottleneck module.
- `tests/test_fuzzyindex.py` and `pytest.ini`: public pytest suite (**do not modify**).
- `bench.py`: reproducible indexing, fuzzy search, and suggestion benchmark (**do not modify**).

## Requirements

1. **Drop-in replacement for `fuzzyindex.engine`**:
   - Replace `fuzzyindex/engine.py` with a compiled module importable as `fuzzyindex.engine` (either a compiled extension placed in `fuzzyindex/` or a thin `engine.py` wrapper delegating to your compiled module).
   - Do not alter a single line of `__init__.py`, `models.py`, `app.py`, `tests/test_fuzzyindex.py`, `pytest.ini`, or `bench.py`.
   - Export the exact public symbols and signatures used by the package and callers:
     - Custom exception classes `DocumentError(Exception)` and `QueryError(Exception)`.
     - Class `MatchResult` exposing attributes `doc_id: str`, `score: float`, `matched_terms: list[str]`, `exact_hits: int`, and `fuzzy_hits: int`.
     - Class `SearchEngine` with constructor `(stopwords=None, synonyms=None, min_token_len=2, case_sensitive=False)` and methods `add_document(doc_id, title, body, tags=None, boost=1.0) -> int`, `remove_document(doc_id) -> bool`, `doc_count() -> int`, `vocab_size() -> int`, `term_doc_frequencies() -> dict[str, int]`, `tag_counts() -> dict[str, int]`, `search(query, limit=10, max_edits=1, required_tags=None, title_weight=2.5) -> list[MatchResult]`, and `suggest(prefix, limit=5, max_edits=1) -> list[str]`.
   - Both positional and keyword arguments matching those names and defaults must work.

2. **Exact Behavioral Parity**:
   - Tokenization extracts maximal contiguous runs of ASCII alphanumerics (`[A-Za-z0-9]`), lowercases unless `case_sensitive=True`, applies single-step synonym mapping, then drops tokens shorter than `min_token_len` or present in `stopwords`.
   - Tags are stripped of whitespace, case-folded when `case_sensitive=False`, deduplicated per document, and ignored if blank.
   - Scoring, IDF, length normalization, fuzzy penalty (`0.6 / dist`), per-query-term best fuzzy tie-breaking, final ranking `(-score, doc_id)`, and `suggest` ranking must match `fuzzyindex/engine.py` (scores within `1e-6`).
   - Raise `DocumentError` with a clear non-empty message for invalid `min_token_len < 1`, empty/whitespace `doc_id`, duplicate `doc_id`, or non-positive/NaN/infinite `boost`.
   - Raise `QueryError` with a clear non-empty message for empty/whitespace `query` or `prefix`, `limit <= 0`, `max_edits` outside `0..3`, or non-positive/NaN/infinite `title_weight`.
   - Never mutate caller-provided lists or dicts (`stopwords`, `synonyms`, `tags`, `required_tags`), and ensure later caller mutations do not affect engine state. Returned lists and dicts must also be independent copies.
   - Handle empty indexes, empty bodies/titles, stopword-only queries, and documents with zero kept tokens cleanly without crashing.

3. **Performance**:
   - All public and hidden tests must pass, `bench.py` must print the exact same `BENCH_HITS` and `BENCH_CHECKSUM`, and `BENCH_ELAPSED` should be markedly faster than the pure-Python baseline (target at least 3x speedup).
