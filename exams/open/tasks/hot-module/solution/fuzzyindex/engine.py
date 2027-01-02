"""Core inverted-index and fuzzy search engine (performance bottleneck)."""

from __future__ import annotations

import math


class DocumentError(Exception):
    """Raised when document or index configuration arguments are invalid."""


class QueryError(Exception):
    """Raised when search or suggestion query parameters are invalid."""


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


def _is_ascii_alnum(ch: str) -> bool:
    c = ord(ch)
    return (48 <= c <= 57) or (65 <= c <= 90) or (97 <= c <= 122)


def _norm(text: str, case_sensitive: bool) -> str:
    return text if case_sensitive else text.lower()


def _tokenize_raw(text: str, case_sensitive: bool) -> list[str]:
    tokens: list[str] = []
    start = -1
    for i, ch in enumerate(text):
        if _is_ascii_alnum(ch):
            if start == -1:
                start = i
        elif start != -1:
            tokens.append(_norm(text[start:i], case_sensitive))
            start = -1
    if start != -1:
        tokens.append(_norm(text[start:], case_sensitive))
    return tokens


def _levenshtein_bounded(a: str, b: str, max_edits: int) -> int:
    """Exact Levenshtein distance when <= max_edits, else max_edits + 1."""
    la, lb = len(a), len(b)
    if abs(la - lb) > max_edits:
        return max_edits + 1
    if a == b:
        return 0
    if la == 0 or lb == 0:
        return la + lb
    prev = list(range(lb + 1))
    curr = [0] * (lb + 1)
    for i in range(1, la + 1):
        curr[0] = i
        ca = a[i - 1]
        row_min = i
        for j in range(1, lb + 1):
            val = min(prev[j] + 1, curr[j - 1] + 1, prev[j - 1] + (0 if ca == b[j - 1] else 1))
            curr[j] = val
            if val < row_min:
                row_min = val
        if row_min > max_edits:
            return max_edits + 1
        prev, curr = curr, prev
    return prev[lb]


class SearchEngine:
    """In-memory inverted index with TF-IDF ranking and Levenshtein fuzzy search."""

    def __init__(
        self,
        stopwords: list[str] | None = None,
        synonyms: dict[str, str] | None = None,
        min_token_len: int = 2,
        case_sensitive: bool = False,
    ) -> None:
        if min_token_len < 1:
            raise DocumentError("min_token_len must be at least 1")
        self._min_token_len = min_token_len
        self._case_sensitive = case_sensitive
        self._stopwords: set[str] = {
            w for s in (stopwords or []) if (w := _norm(s.strip(), case_sensitive))
        }
        self._synonyms: dict[str, str] = {}
        if synonyms is not None:
            for k, v in synonyms.items():
                nk, nv = _norm(k.strip(), case_sensitive), _norm(v.strip(), case_sensitive)
                if nk and nv:
                    self._synonyms[nk] = nv
        self._docs: dict[str, tuple[dict[str, int], dict[str, int], int, set[str], float]] = {}
        self._postings: dict[str, set[str]] = {}
        self._tag_index: dict[str, set[str]] = {}

    def _process_tokens(self, text: str) -> list[str]:
        return [
            mapped
            for raw in _tokenize_raw(text, self._case_sensitive)
            if len(mapped := self._synonyms.get(raw, raw)) >= self._min_token_len
            and mapped not in self._stopwords
        ]

    def _normalize_tags(self, tags: list[str] | None) -> set[str]:
        return {c for t in (tags or []) if (c := _norm(t.strip(), self._case_sensitive))}

    def add_document(
        self,
        doc_id: str,
        title: str,
        body: str,
        tags: list[str] | None = None,
        boost: float = 1.0,
    ) -> int:
        if not doc_id or not doc_id.strip():
            raise DocumentError("doc_id must not be empty")
        if doc_id in self._docs:
            raise DocumentError(f"duplicate doc_id: {doc_id}")
        if boost <= 0.0 or math.isnan(boost) or math.isinf(boost):
            raise DocumentError("boost must be a positive finite number")
        title_tokens = self._process_tokens(title)
        body_tokens = self._process_tokens(body)
        title_tf: dict[str, int] = {}
        for t in title_tokens:
            title_tf[t] = title_tf.get(t, 0) + 1
        body_tf: dict[str, int] = {}
        for t in body_tokens:
            body_tf[t] = body_tf.get(t, 0) + 1
        total_tokens = len(title_tokens) + len(body_tokens)
        norm_tags = self._normalize_tags(tags)
        self._docs[doc_id] = (title_tf, body_tf, total_tokens, norm_tags, float(boost))
        for term in set(title_tf) | set(body_tf):
            self._postings.setdefault(term, set()).add(doc_id)
        for tag in norm_tags:
            self._tag_index.setdefault(tag, set()).add(doc_id)
        return total_tokens

    def remove_document(self, doc_id: str) -> bool:
        entry = self._docs.pop(doc_id, None)
        if entry is None:
            return False
        title_tf, body_tf, _, norm_tags, _ = entry
        for term in set(title_tf) | set(body_tf):
            if (bucket := self._postings.get(term)) is not None:
                bucket.discard(doc_id)
                if not bucket:
                    del self._postings[term]
        for tag in norm_tags:
            if (tb := self._tag_index.get(tag)) is not None:
                tb.discard(doc_id)
                if not tb:
                    del self._tag_index[tag]
        return True

    def doc_count(self) -> int:
        return len(self._docs)

    def vocab_size(self) -> int:
        return len(self._postings)

    def term_doc_frequencies(self) -> dict[str, int]:
        return {term: len(ids) for term, ids in self._postings.items()}

    def tag_counts(self) -> dict[str, int]:
        return {tag: len(ids) for tag, ids in self._tag_index.items()}

    def _idf(self, term: str, total_docs: int) -> float:
        df = len(self._postings.get(term, ()))
        return 1.0 + math.log((total_docs + 1.0) / (df + 1.0))

    def search(
        self,
        query: str,
        limit: int = 10,
        max_edits: int = 1,
        required_tags: list[str] | None = None,
        title_weight: float = 2.5,
    ) -> list[MatchResult]:
        if not query or not query.strip():
            raise QueryError("query must not be empty")
        if limit <= 0:
            raise QueryError("limit must be positive")
        if max_edits < 0 or max_edits > 3:
            raise QueryError("max_edits must be between 0 and 3")
        if title_weight <= 0.0 or math.isnan(title_weight) or math.isinf(title_weight):
            raise QueryError("title_weight must be a positive finite number")

        query_terms = list(dict.fromkeys(self._process_tokens(query)))
        if not query_terms or not self._docs:
            return []

        allowed_docs: set[str] | None = None
        for tag in self._normalize_tags(required_tags):
            tag_docs = self._tag_index.get(tag)
            if not tag_docs:
                return []
            allowed_docs = set(tag_docs) if allowed_docs is None else (allowed_docs & tag_docs)
            if not allowed_docs:
                return []

        total_docs = len(self._docs)
        vocab = list(self._postings.keys())
        term_candidates: list[tuple[str, list[tuple[str, int]]]] = []
        candidate_ids: set[str] = set()
        for qt in query_terms:
            fuzzy: list[tuple[str, int]] = []
            if max_edits > 0:
                for vt in vocab:
                    if vt != qt:
                        d = _levenshtein_bounded(qt, vt, max_edits)
                        if 1 <= d <= max_edits:
                            fuzzy.append((vt, d))
            term_candidates.append((qt, fuzzy))
            if qt in self._postings:
                candidate_ids |= self._postings[qt]
            for vt, _ in fuzzy:
                candidate_ids |= self._postings[vt]

        if allowed_docs is not None:
            candidate_ids &= allowed_docs
        if not candidate_ids:
            return []

        results: list[MatchResult] = []
        for doc_id in candidate_ids:
            title_tf, body_tf, total_tokens, _, boost = self._docs[doc_id]
            len_norm = 1.0 / (1.0 + 0.02 * total_tokens)
            score = 0.0
            exact_hits = 0
            fuzzy_hits = 0
            matched: set[str] = set()
            for qt, fuzzy in term_candidates:
                te, be = title_tf.get(qt, 0), body_tf.get(qt, 0)
                if te > 0 or be > 0:
                    score += self._idf(qt, total_docs) * (be + title_weight * te) * len_norm
                    exact_hits += 1
                    matched.add(qt)
                elif fuzzy:
                    best_d, best_c, best_vt = max_edits + 1, -1.0, ""
                    for vt, d in fuzzy:
                        tf, bf = title_tf.get(vt, 0), body_tf.get(vt, 0)
                        if tf == 0 and bf == 0:
                            continue
                        c = (0.6 / d) * self._idf(vt, total_docs) * (bf + title_weight * tf) * len_norm
                        if (d < best_d) or (d == best_d and (c > best_c or (c == best_c and vt < best_vt))):
                            best_d, best_c, best_vt = d, c, vt
                    if best_vt:
                        score += best_c
                        fuzzy_hits += 1
                        matched.add(best_vt)
            if exact_hits > 0 or fuzzy_hits > 0:
                results.append(MatchResult(doc_id, score * boost, sorted(matched), exact_hits, fuzzy_hits))

        results.sort(key=lambda r: (-r.score, r.doc_id))
        return results[:limit]

    def suggest(self, prefix: str, limit: int = 5, max_edits: int = 1) -> list[str]:
        if not prefix or not prefix.strip():
            raise QueryError("prefix must not be empty")
        if limit <= 0:
            raise QueryError("limit must be positive")
        if max_edits < 0 or max_edits > 3:
            raise QueryError("max_edits must be between 0 and 3")

        norm = self._synonyms.get(_norm(prefix.strip(), self._case_sensitive), _norm(prefix.strip(), self._case_sensitive))
        if not norm or not self._postings:
            return []

        scored: list[tuple[int, int, int, str]] = []
        for term, ids in self._postings.items():
            if term.startswith(norm):
                scored.append((0, 0, -len(ids), term))
            elif max_edits > 0:
                d = _levenshtein_bounded(norm, term, max_edits)
                if 1 <= d <= max_edits:
                    scored.append((1, d, -len(ids), term))
        scored.sort()
        return [item[3] for item in scored[:limit]]
