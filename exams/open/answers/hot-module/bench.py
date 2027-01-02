"""Benchmark for fuzzyindex.

Do NOT modify this file during the optimization task.
"""

from __future__ import annotations

import hashlib
import random
import time

from fuzzyindex import DocumentRecord, SearchApp

PREFIXES = [
    "micro", "hyper", "auto", "multi", "inter", "trans", "super", "meta",
    "proto", "cyber", "cloud", "async", "batch", "stream", "cache", "index",
    "query", "graph", "table", "shard", "frame", "route", "proxy", "trace",
]
STEMS = [
    "parse", "build", "store", "fetch", "merge", "split", "clean", "score",
    "match", "check", "serve", "sched", "alloc", "write", "flush", "watch",
    "guard", "adapt", "scale", "count", "group", "blend", "shift", "track",
    "valid", "comp", "encod", "decod", "searc", "rank", "token", "index",
]
SUFFIXES = [
    "er", "or", "ing", "ed", "ion", "ment", "able", "ity", "ize", "al", "ic", "s",
]
CATEGORIES = ["backend", "frontend", "infra", "data", "security", "search"]
TAGS = [
    "python", "rust", "search", "cache", "sql", "http", "metrics",
    "logging", "storage", "queue", "auth", "billing",
]


def _build_vocab(rng: random.Random) -> list[str]:
    words: set[str] = set()
    for p in PREFIXES:
        for s in STEMS:
            words.add(p + s)
            for suf in SUFFIXES[:4]:
                words.add(p + s + suf)
    for s in STEMS:
        for suf in SUFFIXES:
            words.add(s + suf)
    ordered = sorted(words)
    rng.shuffle(ordered)
    return ordered[:2800]


def _mutate_typo(word: str, rng: random.Random) -> str:
    if len(word) < 4:
        return word
    pos = rng.randint(1, len(word) - 2)
    kind = rng.randint(0, 2)
    if kind == 0:
        return word[:pos] + word[pos + 1 :]
    if kind == 1:
        repl = "x" if word[pos] != "x" else "z"
        return word[:pos] + repl + word[pos + 1 :]
    return word[:pos] + word[pos] + word[pos:]


def run_benchmark() -> tuple[float, str, int]:
    rng = random.Random(20260315)
    vocab = _build_vocab(rng)

    synonyms = {
        "db": "storage",
        "svc": "serve",
        "cfg": "cache",
        "idx": "index",
    }
    app = SearchApp(synonyms=synonyms)

    # Generate 1,200 deterministic documents.
    records: list[DocumentRecord] = []
    for i in range(1200):
        title_words = [vocab[rng.randint(0, len(vocab) - 1)] for _ in range(4)]
        body_words = [vocab[rng.randint(0, len(vocab) - 1)] for _ in range(38)]
        doc_tags = tuple(sorted(rng.sample(TAGS, k=3)))
        records.append(
            DocumentRecord(
                doc_id=f"doc-{i:04d}",
                title=" ".join(title_words),
                body=" ".join(body_words),
                category=CATEGORIES[i % len(CATEGORIES)],
                tags=doc_tags,
                boost=1.0 + (i % 5) * 0.1,
            )
        )

    queries: list[tuple[str, int, list[str] | None]] = []
    for q_idx in range(115):
        w1 = _mutate_typo(vocab[rng.randint(0, len(vocab) - 1)], rng)
        w2 = _mutate_typo(vocab[rng.randint(0, len(vocab) - 1)], rng)
        w3 = vocab[rng.randint(0, len(vocab) - 1)]
        req_tags = [TAGS[q_idx % len(TAGS)]] if q_idx % 3 == 0 else None
        max_edits = 2 if q_idx % 2 == 0 else 1
        queries.append((f"{w1} {w2} {w3}", max_edits, req_tags))

    prefixes = [vocab[rng.randint(0, len(vocab) - 1)][:6] for _ in range(55)]

    t0 = time.perf_counter()
    total_tokens = app.index_many(records)

    digest = hashlib.sha256()
    digest.update(f"tokens={total_tokens};docs={app.stats()['docs']};vocab={app.stats()['vocab']}\n".encode())
    total_hits = 0

    for query, max_edits, req_tags in queries:
        report = app.run_query(query, limit=5, max_edits=max_edits, required_tags=req_tags)
        total_hits += len(report.hits)
        for hit in report.hits:
            line = f"{hit.doc_id}:{hit.score:.4f}:{hit.exact_hits}:{hit.fuzzy_hits}:{','.join(hit.matched_terms)}\n"
            digest.update(line.encode())

    for pref in prefixes:
        sugg = app.engine.suggest(pref, limit=5, max_edits=2)
        digest.update(("S:" + ",".join(sugg) + "\n").encode())

    elapsed = time.perf_counter() - t0
    return elapsed, digest.hexdigest()[:16], total_hits


def main() -> None:
    elapsed, checksum, total_hits = run_benchmark()
    print(f"BENCH_ELAPSED={elapsed:.4f}")
    print(f"BENCH_HITS={total_hits}")
    print(f"BENCH_CHECKSUM={checksum}")


if __name__ == "__main__":
    main()
