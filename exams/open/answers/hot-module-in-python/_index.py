"""Inverted index with bounded Levenshtein matching and TF-IDF ranking."""

from __future__ import annotations
from dataclasses import dataclass, field
from math import isfinite, log



class DocumentError(Exception):
    pass


class QueryError(Exception):
    pass


def validate_query(text: str, field: str, limit: int, max_edits: int):
    if not text.strip():
        raise QueryError(f"{field} must not be empty")
    if limit <= 0:
        raise QueryError("limit must be positive")
    if max_edits < 0 or max_edits > 3:
        raise QueryError("max_edits must be between 0 and 3")


def distance(a: list[int], b: list[int], i: int, j: int, budget: int) -> int:
    """Return the distance of the suffixes, capped at budget + 1."""
    gap = (len(a) - i) - (len(b) - j)
    if abs(gap) > budget:
        return budget + 1
    x = i
    y = j
    while x < len(a) and y < len(b) and a[x] == b[y]:
        x += 1
        y += 1
    if x == len(a) or y == len(b):
        return abs(gap)
    if budget == 0:
        return 1

    # Only branch at a mismatch, at most three levels deep. Skip any edit
    # that would leave too few operations to reconcile the lengths.
    best = budget
    if abs(gap) < budget:
        best = distance(a, b, x + 1, y + 1, budget - 1)
    if abs(gap - 1) < budget:
        best = min(best, distance(a, b, x + 1, y, budget - 1))
    if abs(gap + 1) < budget:
        best = min(best, distance(a, b, x, y + 1, budget - 1))
    return best + 1


@dataclass
class Score:
    value: float = 0.0
    exact: int = 0
    fuzzy: int = 0
    terms: set[str] = field(default_factory=set)


@dataclass
class Index:
    minimum: int
    sensitive: bool
    stopwords: set[str] = field(default_factory=set)
    synonyms: dict[str, str] = field(default_factory=dict)
    # Document terms, tags, length normalization and boost.
    docs: dict[str, tuple[list[str], set[str], float, float]] = field(default_factory=dict)
    tags: dict[str, int] = field(default_factory=dict)
    # Store (title TF, body TF) in each posting and decode each word once.
    postings: dict[str, dict[str, tuple[int, int]]] = field(default_factory=dict)
    codes: dict[str, list[int]] = field(default_factory=dict)

    def normalize(self, text: str) -> str:
        return text if self.sensitive else text.lower()

    def labels(self, values: list[str]) -> set[str]:
        result: set[str] = set()
        for value in values:
            label = self.normalize(value.strip())
            if label:
                result.add(label)
        return result

    def tokens(self, text: str) -> list[str]:
        result: list[str] = []
        token = ""
        for ch in text + " ":
            n = ord(ch)
            if 48 <= n <= 57 or 65 <= n <= 90 or 97 <= n <= 122:
                token += ch
                continue
            if not token:
                continue
            raw = self.normalize(token)
            token = ""
            word = self.synonyms.get(raw, raw)
            if len(word) >= self.minimum and word not in self.stopwords:
                result.append(word)
        return result

    def add_document(
        self, doc_id: str, title: str, body: str, tags: list[str], boost: float
    ) -> int:
        if not doc_id.strip():
            raise DocumentError("doc_id must not be empty")
        if doc_id in self.docs:
            raise DocumentError(f"duplicate doc_id: {doc_id}")
        if boost <= 0.0 or not isfinite(boost):
            raise DocumentError("boost must be a positive finite number")

        titles = self.tokens(title)
        bodies = self.tokens(body)
        counts: dict[str, tuple[int, int]] = {}
        for word in titles:
            counts[word] = (counts.get(word, (0, 0))[0] + 1, 0)
        for word in bodies:
            t, b = counts.get(word, (0, 0))
            counts[word] = (t, b + 1)
        for term, pair in counts.items():
            if term not in self.postings:
                self.codes[term] = [ord(ch) for ch in term]
                self.postings[term] = {}
            self.postings[term][doc_id] = pair

        labels = self.labels(tags)
        for tag in labels:
            self.tags[tag] = self.tags.get(tag, 0) + 1
        total = len(titles) + len(bodies)
        self.docs[doc_id] = (list(counts.keys()), labels, 1.0 / (1.0 + 0.02 * total), boost)
        return total

    def remove_document(self, doc_id: str) -> bool:
        doc = self.docs.pop(doc_id, None)
        if doc is None:
            return False
        for word in doc[0]:
            bucket = self.postings[word]
            del bucket[doc_id]
            if not bucket:
                del self.postings[word]
                del self.codes[word]
        for tag in doc[1]:
            self.tags[tag] -= 1
            if self.tags[tag] == 0:
                del self.tags[tag]
        return True

    def doc_count(self) -> int:
        return len(self.docs)

    def vocab_size(self) -> int:
        return len(self.postings)

    def term_doc_frequencies(self) -> dict[str, int]:
        return {term: len(ids) for term, ids in self.postings.items()}

    def tag_counts(self) -> dict[str, int]:
        return self.tags.copy()

    def candidates(self, word: str, edits: int, prefix: bool) -> list[tuple[str, int]]:
        result: list[tuple[str, int]] = []
        if not prefix and edits == 0:
            if word in self.postings:
                result.append((word, 0))
            return result
        query = [ord(ch) for ch in word]
        for term, chars in self.codes.items():
            if prefix and term.startswith(word):
                result.append((term, 0))
            elif edits > 0:
                d = distance(query, chars, 0, 0, edits)
                if d <= edits:
                    result.append((term, d))
        return result

    def search(
        self, query: str, limit: int, max_edits: int, required_tags: list[str], title_weight: float
    ) -> list[tuple[str, float, list[str], int, int]]:
        validate_query(query, "query", limit, max_edits)
        if title_weight <= 0.0 or not isfinite(title_weight):
            raise QueryError("title_weight must be a positive finite number")

        required = self.labels(required_tags)
        for tag in required:
            if tag not in self.tags:
                return []
        scores: dict[str, Score] = {}
        # Preserve query order for floating-point addition. For each query
        # word keep exactly one posting per document; distance zero wins.
        for word in set(self.tokens(query)):
            best: dict[str, tuple[int, float, str]] = {}
            for term, d in self.candidates(word, max_edits, False):
                bucket = self.postings[term]
                idf = 1.0 + log((len(self.docs) + 1.0) / (len(bucket) + 1.0))
                factor = idf if d == 0 else (0.6 / d) * idf
                for doc_id, pair in bucket.items():
                    doc = self.docs[doc_id]
                    if not required.issubset(doc[1]):
                        continue
                    contribution = factor * (pair[1] + title_weight * pair[0]) * doc[2]
                    key = (d, -contribution, term)
                    if doc_id not in best or key < best[doc_id]:
                        best[doc_id] = key
            for name, winner in best.items():
                score = scores.setdefault(name, Score())
                score.value -= winner[1]
                score.terms.add(winner[2])
                if winner[0] == 0:
                    score.exact += 1
                else:
                    score.fuzzy += 1

        ranked = sorted([(-s.value * self.docs[k][3], k) for k, s in scores.items()])
        rows: list[tuple[str, float, list[str], int, int]] = []
        for negative, identifier in ranked[:limit]:
            hit = scores[identifier]
            rows.append((identifier, -negative, sorted(hit.terms), hit.exact, hit.fuzzy))
        return rows

    def suggest(self, prefix: str, limit: int, max_edits: int) -> list[str]:
        validate_query(prefix, "prefix", limit, max_edits)
        raw = self.normalize(prefix.strip())
        word = self.synonyms.get(raw, raw)
        ranked = sorted(
            [
                (d, -len(self.postings[term]), term)
                for term, d in self.candidates(word, max_edits, True)
            ]
        )
        return [entry[2] for entry in ranked[:limit]]


def make_index(
    stopwords: list[str], synonyms: dict[str, str], minimum: int, sensitive: bool
) -> Index:
    if minimum < 1:
        raise DocumentError("min_token_len must be at least 1")
    index = Index(minimum, sensitive)
    index.stopwords = index.labels(stopwords)
    for key, value in synonyms.items():
        source = index.normalize(key.strip())
        target = index.normalize(value.strip())
        if source and target:
            index.synonyms[source] = target
    return index
