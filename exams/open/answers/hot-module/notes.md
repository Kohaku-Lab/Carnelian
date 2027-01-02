# fuzzyindex — Carnelian 0.0.1

- [x] Read reference and measure `python -B given/bench.py`: 3.3020 s, 575 hits, `c102f8e92fdee215`.
- [x] Implement the compiled index, distance, scoring and suggestions.
- [x] Compare with the reference, run public tests and measure the replacement.

## Verification and performance

Run `source env.sh` at the task root, then `cd work`, `python -B -m pytest -q -p no:cacheprovider` and `python -B bench.py`. First import compiles the extension outside the benchmark timer. All 8 public tests passed. The benchmark took 0.0655 s (50.4x), with the same 575 hits and checksum. All six protected files are byte-identical. `carnelian check` and `carnelian format --check` passed.

Compared search and suggestions with the reference on all 62 nonempty binary words through length five at budgets 0–3, and on 1,440 random query/suggestion pairs during insertions and removals (seed 884). Checked signatures, validation and independence of returned collections separately. Hidden tests were not available.

The hardest part was keeping the exact best match per document and query word while scoring directly from postings. The minimum `(distance, -contribution, word)` implements the tie-breaks, including exact matches. The edit limit of three lets the distance routine branch only at mismatches without building a matrix. `carnelian explain` showed no copies in the distance routine. No unexpected runtime slowdown observed.

## Boundary

Use a Python facade for the original signatures and `MatchResult`. A list read from an exported class field would be read-only (`docs/python/README.md`); callers must be able to edit `hit.matched_terms` independently. Return rows from Carnelian and construct only the selected hits in Python.

## Wanted in Carnelian

`from std.regex import find_iter` with `for found in find_iter("[A-Za-z0-9]+", text): raw = self.normalize(found.text)` passed `carnelian check`, but Python import failed in generated `program.rs:1432` with `error[E0277]: the trait bound regex::Regex: Apart is not satisfied` at `carnelian_std::Apart::apart_in(&self._regex, copies)`. This looks like a compiler/library bug: the documented iterator is local, not exported or copied by my code. I used a single pass over characters with an ASCII range check and a trailing separator instead.
