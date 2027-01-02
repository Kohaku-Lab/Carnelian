"""Hidden acceptance checker for the hot-module task.

Usage:
    python hidden/check.py FOLDER [--run "python ..."] [--max-bench-seconds N]
"""

from __future__ import annotations

import argparse
import json
import os
import shlex
import subprocess
import sys
import tempfile
from pathlib import Path

TASK_DIR = Path(__file__).resolve().parent.parent
GIVEN_DIR = TASK_DIR / "given"

PROTECTED_FILES = [
    "fuzzyindex/__init__.py",
    "fuzzyindex/models.py",
    "fuzzyindex/app.py",
    "tests/test_fuzzyindex.py",
    "pytest.ini",
    "bench.py",
]

EXPECTED_BENCH_HITS = 575
EXPECTED_BENCH_CHECKSUM = "c102f8e92fdee215"

# Embedded probe script executed inside the target Python interpreter against FOLDER.
HIDDEN_PROBE_SCRIPT = r'''
import json
import math
import sys
import traceback

sys.path.insert(0, sys.argv[1])

results = []

def run_check(name, fn):
    try:
        fn()
        results.append({"name": name, "passed": True, "detail": ""})
    except AssertionError as exc:
        results.append({"name": name, "passed": False, "detail": str(exc)})
    except Exception as exc:
        tb = traceback.format_exc(limit=3).strip().splitlines()[-1]
        results.append({"name": name, "passed": False, "detail": f"Unexpected {type(exc).__name__}: {exc} ({tb})"})

def assert_eq(actual, expected, msg=""):
    if actual != expected:
        prefix = f"{msg}: " if msg else ""
        raise AssertionError(f"{prefix}expected {expected!r}, got {actual!r}")

def assert_close(actual, expected, tol=1e-6, msg=""):
    if not (isinstance(actual, (int, float)) and abs(actual - expected) <= tol):
        prefix = f"{msg}: " if msg else ""
        raise AssertionError(f"{prefix}expected {expected!r} (+/- {tol}), got {actual!r}")

def assert_raises_exact(exc_type, fn, expected_substrs, label):
    try:
        fn()
    except Exception as exc:
        if not isinstance(exc, exc_type):
            raise AssertionError(
                f"{label}: expected exception {exc_type.__name__}, got {type(exc).__name__}: {exc!r}"
            )
        msg = str(exc).strip()
        if not msg:
            raise AssertionError(f"{label}: exception {exc_type.__name__} had empty message")
        low = msg.lower()
        if expected_substrs and not any(s in low for s in expected_substrs):
            raise AssertionError(
                f"{label}: exception message {msg!r} did not mention any of {expected_substrs!r}"
            )
        return
    raise AssertionError(f"{label}: expected {exc_type.__name__} to be raised, but no exception occurred")

import fuzzyindex
from fuzzyindex import DocumentError, DocumentRecord, MatchResult, QueryError, SearchApp, SearchEngine, format_report

def check_public_tests():
    # Mirror public tests without requiring pytest in the target interpreter.
    app = SearchApp(synonyms={"js": "javascript", "py": "python"})
    app.index_many([
        DocumentRecord("doc-1", "Python Concurrency Guide", "Threads, processes, and task queues in Python applications.", "guides", ("python", "backend"), 1.0),
        DocumentRecord("doc-2", "JavaScript Event Loop", "Understanding callbacks, promises, and browser rendering frames.", "guides", ("javascript", "frontend"), 1.0),
        DocumentRecord("doc-3", "Fast Text Search Indexing", "Inverted indexes and edit distance make fuzzy search practical.", "architecture", ("search", "backend"), 1.2),
        DocumentRecord("doc-4", "Database Migration Checklist", "Zero-downtime schema migrations for relational databases.", "ops", ("database", "backend"), 1.0),
    ])
    rep = app.run_query("search indexing", max_edits=0)
    assert_eq([h.doc_id for h in rep.hits], ["doc-3"], "exact search doc_id")
    assert_eq(rep.hits[0].matched_terms, ("indexing", "search"), "matched_terms")
    rep_fuzzy = app.run_query("pyhton concurency", max_edits=2)
    assert_eq(rep_fuzzy.hits[0].doc_id, "doc-1", "fuzzy top hit")
    rep_syn = app.run_query("js promises", max_edits=0)
    assert_eq([h.doc_id for h in rep_syn.hits], ["doc-2"], "synonym query")
    rep_tag = app.run_query("guide", required_tags=["backend"], max_edits=0)
    assert_eq([h.doc_id for h in rep_tag.hits], ["doc-1"], "tag filter")
    sugg = app.engine.suggest("migrat", limit=3, max_edits=1)
    assert "migration" in sugg and "migrations" in sugg, f"suggest missing migration(s): got {sugg!r}"
    assert_eq(app.delete_record("doc-4"), True, "delete existing")
    assert_eq(app.delete_record("doc-4"), False, "delete missing")
    assert_eq(app.stats()["docs"], 3, "doc count after delete")

def check_document_exceptions():
    assert_raises_exact(DocumentError, lambda: SearchEngine(min_token_len=0), ["min_token_len", "1", "positive"], "min_token_len=0")
    assert_raises_exact(DocumentError, lambda: SearchEngine(min_token_len=-3), ["min_token_len", "1", "positive"], "min_token_len=-3")
    eng = SearchEngine()
    assert_raises_exact(DocumentError, lambda: eng.add_document("", "T", "B"), ["doc_id", "empty"], "empty doc_id")
    assert_raises_exact(DocumentError, lambda: eng.add_document("   \t\n", "T", "B"), ["doc_id", "empty"], "whitespace doc_id")
    assert_raises_exact(DocumentError, lambda: eng.add_document("d1", "T", "B", boost=0.0), ["boost", "positive"], "boost=0")
    assert_raises_exact(DocumentError, lambda: eng.add_document("d1", "T", "B", boost=-1.5), ["boost", "positive"], "boost<0")
    assert_raises_exact(DocumentError, lambda: eng.add_document("d1", "T", "B", boost=float("nan")), ["boost", "finite", "positive"], "boost=nan")
    assert_raises_exact(DocumentError, lambda: eng.add_document("d1", "T", "B", boost=float("inf")), ["boost", "finite", "positive"], "boost=inf")
    eng.add_document("d1", "Hello", "World")
    assert_raises_exact(DocumentError, lambda: eng.add_document("d1", "Other", "Body"), ["duplicate", "d1"], "duplicate doc_id")
    # Ensure failed add did not corrupt state
    assert_eq(eng.doc_count(), 1, "doc_count after failed duplicate")

def check_query_exceptions():
    eng = SearchEngine()
    eng.add_document("d1", "Alpha", "Beta")
    assert_raises_exact(QueryError, lambda: eng.search(""), ["query", "empty"], "empty query")
    assert_raises_exact(QueryError, lambda: eng.search(" \t\r\n "), ["query", "empty"], "whitespace query")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", limit=0), ["limit", "positive"], "limit=0")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", limit=-5), ["limit", "positive"], "limit<0")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", max_edits=-1), ["max_edits", "0", "3"], "max_edits=-1")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", max_edits=4), ["max_edits", "0", "3"], "max_edits=4")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", title_weight=0.0), ["title_weight", "positive"], "title_weight=0")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", title_weight=-2.0), ["title_weight", "positive"], "title_weight<0")
    assert_raises_exact(QueryError, lambda: eng.search("alpha", title_weight=float("nan")), ["title_weight", "finite", "positive"], "title_weight=nan")
    assert_raises_exact(QueryError, lambda: eng.suggest(""), ["prefix", "empty"], "empty suggest prefix")
    assert_raises_exact(QueryError, lambda: eng.suggest("   "), ["prefix", "empty"], "whitespace suggest prefix")
    assert_raises_exact(QueryError, lambda: eng.suggest("al", limit=0), ["limit", "positive"], "suggest limit=0")
    assert_raises_exact(QueryError, lambda: eng.suggest("al", max_edits=-1), ["max_edits", "0", "3"], "suggest max_edits=-1")
    assert_raises_exact(QueryError, lambda: eng.suggest("al", max_edits=4), ["max_edits", "0", "3"], "suggest max_edits=4")

def check_input_immutability():
    stopwords = ["The", "and", "  or  "]
    stopwords_snap = list(stopwords)
    synonyms = {"JS": "JavaScript", "py": "python"}
    synonyms_snap = dict(synonyms)

    eng = SearchEngine(stopwords=stopwords, synonyms=synonyms)
    assert_eq(stopwords, stopwords_snap, "stopwords mutated by __init__")
    assert_eq(synonyms, synonyms_snap, "synonyms mutated by __init__")

    # Mutate caller collections AFTER init; engine must remain unaffected
    stopwords.append("python")
    synonyms["python"] = "ruby"

    tags = ["Backend", "  API ", "backend", ""]
    tags_snap = list(tags)
    eng.add_document("d1", "JS Guide", "Python server API", tags=tags)
    assert_eq(tags, tags_snap, "tags list mutated by add_document")
    tags.append("secret")
    tags[0] = "corrupted"

    req_tags = ["  API", "Backend  "]
    req_snap = list(req_tags)
    hits = eng.search("py server", required_tags=req_tags)
    assert_eq(req_tags, req_snap, "required_tags mutated by search")
    assert_eq([h.doc_id for h in hits], ["d1"], "search unaffected by post-init caller mutations")
    assert_eq(eng.tag_counts(), {"api": 1, "backend": 1}, "tag_counts unaffected by post-add caller tag mutation")

    # Mutating returned dicts/lists must not corrupt engine state
    tdf = eng.term_doc_frequencies()
    tdf["javascript"] = 999
    tdf["injected"] = 1
    assert_eq(eng.term_doc_frequencies().get("javascript"), 1, "term_doc_frequencies leaked internal state")
    assert "injected" not in eng.term_doc_frequencies(), "term_doc_frequencies leaked injected key"

    tc = eng.tag_counts()
    tc["api"] = 42
    assert_eq(eng.tag_counts()["api"], 1, "tag_counts leaked internal state")

    hits[0].matched_terms.append("bogus")
    hits2 = eng.search("py server", required_tags=["api"])
    assert "bogus" not in hits2[0].matched_terms, "MatchResult.matched_terms aliased internal state"

def check_empty_inputs():
    eng = SearchEngine(stopwords=["the", "and"])
    assert_eq(eng.doc_count(), 0, "empty doc_count")
    assert_eq(eng.vocab_size(), 0, "empty vocab_size")
    assert_eq(eng.term_doc_frequencies(), {}, "empty term_doc_frequencies")
    assert_eq(eng.tag_counts(), {}, "empty tag_counts")
    assert_eq(eng.search("hello"), [], "search on empty index")
    assert_eq(eng.suggest("hel"), [], "suggest on empty index")
    assert_eq(eng.remove_document("nope"), False, "remove from empty index")

    # Document with empty title/body and zero kept tokens
    kept = eng.add_document("empty-1", "", "", tags=[], boost=1.0)
    assert_eq(kept, 0, "empty doc kept tokens")
    kept2 = eng.add_document("stop-only", "the and", "!!! --- a", tags=["  ", ""])
    assert_eq(kept2, 0, "stopword/short-only doc kept tokens")
    assert_eq(eng.doc_count(), 2, "doc_count with empty-token docs")
    assert_eq(eng.vocab_size(), 0, "vocab_size still 0")
    assert_eq(eng.tag_counts(), {}, "blank tags ignored")

    # Add one real doc and run stopword-only / punctuation-only queries
    eng.add_document("real-1", "Rust Parser", "Fast lexer and parser")
    assert_eq(eng.search("the and"), [], "stopword-only query returns []")
    assert_eq(eng.search("!!! ???"), [], "punctuation-only query returns []")
    assert_eq(eng.search("a b"), [], "short-token-only query returns []")
    assert_eq(eng.search("parser", required_tags=[]), [eng.search("parser")[0]] if False else eng.search("parser") and eng.search("parser", required_tags=["  "]), "dummy") if False else None
    assert_eq([h.doc_id for h in eng.search("parser", required_tags=[])], ["real-1"], "empty required_tags matches all")
    assert_eq([h.doc_id for h in eng.search("parser", required_tags=["   ", ""])], ["real-1"], "blank required_tags ignored")

def check_scoring_and_tiebreak():
    eng = SearchEngine(min_token_len=2)
    eng.add_document("doc-b", "Widget", "alpha beta gamma", boost=1.0)
    eng.add_document("doc-a", "Widget", "alpha beta gamma", boost=1.0)
    eng.add_document("doc-c", "Alpha", "widget beta gamma", boost=1.0)
    eng.add_document("doc-d", "Widget", "alpha beta gamma", boost=2.0)

    # Exact formula check for query="widget", max_edits=0, title_weight=2.5
    # N=4, df("widget")=4 => idf = 1 + ln(5/5) = 1.0
    # total_tokens=4 for all => len_norm = 1 / (1 + 0.08) = 1 / 1.08
    # doc-d: title_tf=1 -> 1.0 * 2.5 * (1/1.08) * 2.0
    # doc-a, doc-b: 1.0 * 2.5 * (1/1.08) * 1.0 (tie -> doc-a before doc-b)
    # doc-c: body_tf=1 -> 1.0 * 1.0 * (1/1.08) * 1.0
    hits = eng.search("widget", limit=10, max_edits=0, title_weight=2.5)
    assert_eq([h.doc_id for h in hits], ["doc-d", "doc-a", "doc-b", "doc-c"], "ranking + deterministic tie-break")
    expected_norm = 1.0 / 1.08
    assert_close(hits[0].score, 2.5 * expected_norm * 2.0, msg="doc-d score")
    assert_close(hits[1].score, 2.5 * expected_norm, msg="doc-a score")
    assert_close(hits[2].score, 2.5 * expected_norm, msg="doc-b score")
    assert_close(hits[3].score, 1.0 * expected_norm, msg="doc-c score")

    # Test title_weight parameter effect: doc-d (0.5 * boost 2.0 = 1.0) ties doc-c (body 1.0 * boost 1.0),
    # so doc-c precedes doc-d by doc_id tie-break, while doc-a/doc-b have 0.5 * norm.
    hits_low_title = eng.search("widget", limit=10, max_edits=0, title_weight=0.5)
    assert_eq([h.doc_id for h in hits_low_title], ["doc-c", "doc-d", "doc-a", "doc-b"], "lower title_weight ranking")
    assert_close(hits_low_title[-1].score, 0.5 * expected_norm, msg="lower title_weight score")

def check_fuzzy_tiebreak_and_duplicate_query_terms():
    eng = SearchEngine(min_token_len=2)
    # doc-1 has two fuzzy candidates at distance 1 from "cat": "bat" (df=1) and "hat" (df=1)
    # Both have identical tf and idf -> lexicographically smaller "bat" must be chosen!
    eng.add_document("doc-1", "", "hat bat")
    # doc-2 has "cart" (dist 1) and "card" (dist 2) -> dist 1 ("cart") wins over dist 2
    eng.add_document("doc-2", "", "card cart")
    # doc-3 has exact "cat" AND fuzzy "mat" -> exact must win, fuzzy_hits=0
    eng.add_document("doc-3", "", "cat mat")

    hits = eng.search("cat cat", max_edits=2)  # duplicate query terms deduplicated!
    by_id = {h.doc_id: h for h in hits}
    assert_eq(set(by_id.keys()), {"doc-1", "doc-2", "doc-3"}, "all 3 docs match")
    assert_eq(by_id["doc-3"].exact_hits, 1, "duplicate query term counted once (exact)")
    assert_eq(by_id["doc-3"].fuzzy_hits, 0, "exact match suppresses fuzzy for same query term")
    assert_eq(by_id["doc-3"].matched_terms, ["cat"], "exact matched_terms")
    assert_eq(by_id["doc-1"].exact_hits, 0, "doc-1 exact_hits")
    assert_eq(by_id["doc-1"].fuzzy_hits, 1, "doc-1 fuzzy_hits")
    assert_eq(by_id["doc-1"].matched_terms, ["bat"], "doc-1 fuzzy lex tie-break picks bat over hat")
    assert_eq(by_id["doc-2"].matched_terms, ["cart"], "doc-2 picks smaller edit distance cart")

def check_case_sensitivity_and_single_step_synonyms():
    # Single-step synonym: a->b, b->c must map "a" to "b", NOT "c".
    eng_cs = SearchEngine(
        stopwords=["Stop"],
        synonyms={"Py": "Python", "Python": "Snake"},
        min_token_len=2,
        case_sensitive=True,
    )
    eng_cs.add_document("d1", "Py Guide", "Stop stop python Python", tags=["Prod"])
    assert_eq(eng_cs.search("py", max_edits=0), [], "case_sensitive misses lowercase py")
    hits = eng_cs.search("Py", max_edits=0)
    assert_eq([h.doc_id for h in hits], ["d1"], "case_sensitive synonym Py->Python")
    assert_eq(hits[0].matched_terms, ["Python"], "single-step synonym does not chain to Snake")
    assert_eq(eng_cs.search("Stop", max_edits=0), [], "case_sensitive stopword Stop filtered")
    assert_eq([h.doc_id for h in eng_cs.search("stop", max_edits=0)], ["d1"], "lowercase stop kept")
    assert_eq(eng_cs.search("Python", required_tags=["prod"], max_edits=0), [], "case_sensitive tag filter")
    assert_eq([h.doc_id for h in eng_cs.search("Python", required_tags=["Prod"], max_edits=0)], ["d1"], "case_sensitive tag exact match")

def check_suggest_ranking_and_remove_cleanup():
    eng = SearchEngine(min_token_len=2)
    eng.add_document("d1", "cache caching cached", "clash")
    eng.add_document("d2", "cache", "cash")
    eng.add_document("d3", "cached", "batch")
    # Prefix "cach": exact prefix matches are cache(df=2), cached(df=2), caching(df=1)
    # Tie on df=2 -> "cache" before "cached"
    # Fuzzy within edit distance 1 of "cach": "cash"(df=1, d=1)
    sugg = eng.suggest("cach", limit=5, max_edits=1)
    assert_eq(sugg, ["cache", "cached", "caching", "cash"], "suggest ranking order")

    # Remove d1 & d2 -> "cache", "caching", "clash", "cash" must disappear from vocab!
    assert_eq(eng.remove_document("d1"), True, "remove d1")
    assert_eq(eng.remove_document("d2"), True, "remove d2")
    assert_eq(eng.vocab_size(), 2, "vocab_size cleaned up after removals")
    assert_eq(eng.term_doc_frequencies(), {"cached": 1, "batch": 1}, "postings cleaned up")
    assert_eq(eng.suggest("cach", limit=5, max_edits=1), ["cached"], "suggest after removals")

def check_non_ascii_delimiters_and_positional_args():
    eng = SearchEngine(["the"], {"db": "database"}, 3, False)
    count = eng.add_document("d1", "café—db", "hello…world 12345", ["ops"], 1.5)
    # Tokens: "caf"(3), "db"->"database"(8), "hello"(5), "world"(5), "12345"(5) => 5 tokens
    assert_eq(count, 5, "non-ASCII delimiter tokenization count")
    hits = eng.search("database 12345", 5, 0, ["ops"], 2.0)
    assert_eq([h.doc_id for h in hits], ["d1"], "positional args search")
    assert_eq(hits[0].matched_terms, ["12345", "database"], "non-ASCII delimiter matched terms")

run_check("public_api_smoke", check_public_tests)
run_check("document_exceptions_and_messages", check_document_exceptions)
run_check("query_exceptions_and_messages", check_query_exceptions)
run_check("input_and_output_immutability", check_input_immutability)
run_check("empty_inputs_and_zero_token_docs", check_empty_inputs)
run_check("scoring_formula_and_tiebreak", check_scoring_and_tiebreak)
run_check("fuzzy_tiebreak_and_dedup_query", check_fuzzy_tiebreak_and_duplicate_query_terms)
run_check("case_sensitivity_and_single_step_synonyms", check_case_sensitivity_and_single_step_synonyms)
run_check("suggest_ranking_and_remove_cleanup", check_suggest_ranking_and_remove_cleanup)
run_check("non_ascii_delimiters_and_positional_args", check_non_ascii_delimiters_and_positional_args)

print(json.dumps(results))
'''


def split_run_cmd(cmd: str) -> list[str]:
    if os.name == "nt":
        # Preserve Windows backslashes when splitting quoted commands.
        parts = shlex.split(cmd, posix=False)
        return [p[1:-1] if len(p) >= 2 and p[0] == p[-1] and p[0] in ('"', "'") else p for p in parts]
    return shlex.split(cmd)


def normalize_text(path: Path) -> str:
    return path.read_text(encoding="utf-8").replace("\r\n", "\n")


def check_unmodified_files(folder: Path) -> tuple[bool, str]:
    diffs: list[str] = []
    for rel in PROTECTED_FILES:
        given_file = GIVEN_DIR / rel
        sub_file = folder / rel
        if not sub_file.exists():
            diffs.append(f"missing required file: {rel}")
            continue
        if normalize_text(given_file) != normalize_text(sub_file):
            diffs.append(f"modified protected file: {rel}")
    if diffs:
        return False, "; ".join(diffs)
    return True, ""


def run_hidden_probe(folder: Path, py_cmd: list[str]) -> list[dict]:
    with tempfile.NamedTemporaryFile("w", suffix=".py", delete=False, encoding="utf-8") as tmp:
        tmp.write(HIDDEN_PROBE_SCRIPT)
        probe_path = Path(tmp.name)
    try:
        proc = subprocess.run(
            [*py_cmd, str(probe_path), str(folder.resolve())],
            capture_output=True,
            text=True,
            timeout=30,
        )
        if proc.returncode != 0:
            err = (proc.stderr or proc.stdout).strip()
            return [{"name": "hidden_probe_execution", "passed": False, "detail": f"probe crashed (rc={proc.returncode}): {err}"}]
        lines = [ln for ln in proc.stdout.splitlines() if ln.strip()]
        if not lines:
            return [{"name": "hidden_probe_execution", "passed": False, "detail": "probe produced no output"}]
        return json.loads(lines[-1])
    except subprocess.TimeoutExpired:
        return [{"name": "hidden_probe_execution", "passed": False, "detail": "probe timed out after 30s"}]
    finally:
        probe_path.unlink(missing_ok=True)


def run_bench_check(folder: Path, py_cmd: list[str], max_seconds: float | None) -> tuple[bool, str]:
    bench_path = folder / "bench.py"
    if not bench_path.exists():
        return False, "bench.py is missing"
    env = os.environ.copy()
    env["PYTHONPATH"] = str(folder.resolve()) + (os.pathsep + env["PYTHONPATH"] if env.get("PYTHONPATH") else "")
    try:
        proc = subprocess.run(
            [*py_cmd, str(bench_path)],
            cwd=str(folder),
            env=env,
            capture_output=True,
            text=True,
            timeout=30,
        )
    except subprocess.TimeoutExpired:
        return False, "bench.py timed out after 30s"
    if proc.returncode != 0:
        return False, f"bench.py exited with {proc.returncode}: {(proc.stderr or proc.stdout).strip()}"

    kv: dict[str, str] = {}
    for line in proc.stdout.replace("\r\n", "\n").splitlines():
        if "=" in line:
            k, v = line.split("=", 1)
            kv[k.strip()] = v.strip()

    errors: list[str] = []
    if kv.get("BENCH_HITS") != str(EXPECTED_BENCH_HITS):
        errors.append(f"BENCH_HITS expected {EXPECTED_BENCH_HITS}, got {kv.get('BENCH_HITS')!r}")
    if kv.get("BENCH_CHECKSUM") != EXPECTED_BENCH_CHECKSUM:
        errors.append(f"BENCH_CHECKSUM expected {EXPECTED_BENCH_CHECKSUM!r}, got {kv.get('BENCH_CHECKSUM')!r}")
    elapsed_str = kv.get("BENCH_ELAPSED")
    try:
        elapsed = float(elapsed_str) if elapsed_str is not None else -1.0
    except ValueError:
        elapsed = -1.0
        errors.append(f"invalid BENCH_ELAPSED: {elapsed_str!r}")
    if max_seconds is not None and elapsed > max_seconds:
        errors.append(f"BENCH_ELAPSED={elapsed:.4f}s exceeded limit {max_seconds:.4f}s")

    if errors:
        return False, "; ".join(errors)
    return True, f"elapsed={elapsed:.4f}s hits={EXPECTED_BENCH_HITS} checksum={EXPECTED_BENCH_CHECKSUM}"


def main() -> int:
    parser = argparse.ArgumentParser(description="Hidden acceptance suite for hot-module.")
    parser.add_argument("folder", help="Path to submission directory (copy of given/ with replaced engine).")
    parser.add_argument(
        "--run",
        dest="run_cmd",
        default=None,
        help="Python command used to import and test the submission (default: current Python interpreter).",
    )
    parser.add_argument(
        "--max-bench-seconds",
        type=float,
        default=None,
        help="Optional maximum allowed BENCH_ELAPSED time in seconds.",
    )
    args = parser.parse_args()

    folder = Path(args.folder).resolve()
    if not folder.is_dir():
        print(f"FAIL [folder_exists]: directory not found: {folder}")
        print("SUMMARY: 0/1 passed")
        return 1

    py_cmd = split_run_cmd(args.run_cmd) if args.run_cmd else [sys.executable]

    checks: list[tuple[str, bool, str]] = []
    ok_files, detail_files = check_unmodified_files(folder)
    checks.append(("outer_python_unmodified", ok_files, detail_files))

    for item in run_hidden_probe(folder, py_cmd):
        checks.append((item["name"], bool(item["passed"]), item.get("detail", "")))

    ok_bench, detail_bench = run_bench_check(folder, py_cmd, args.max_bench_seconds)
    checks.append(("benchmark_checksum_and_timing", ok_bench, detail_bench))

    passed = 0
    for name, ok, detail in checks:
        status = "PASS" if ok else "FAIL"
        if ok:
            passed += 1
        suffix = f" ({detail})" if detail else ""
        print(f"{status} [{name}]{suffix}")

    total = len(checks)
    print(f"SUMMARY: {passed}/{total} passed")
    return 0 if passed == total else 1


if __name__ == "__main__":
    raise SystemExit(main())
