# Notes on Confidence per Task

- **01-inventory**: Least confident about mutating an `Item` returned by a non-`mutable self` lookup method (`require_item`) inside `execute(mutable self, ...)`, and whether `int(parts[2]) or raise CommandError(...)` cleanly wraps `ParseError`.
- **02-expr-eval**: Least confident about `return match op:` expression syntax nested inside a `match` statement arm, and whether an exception class with fields (`EvalError`) works without defining `__str__`.
- **03-sales-report**: Least confident about whether `std.json.parse` always decodes `2.0` as `Json.Float` (distinct from `Json.Int`) and whether `by_region.setdefault(key, GroupStats()).add(...)` works cleanly with all-default fields.
- **04-ledger-transfer**: Least confident about three-level exception inheritance (`Exception -> LedgerError -> AccountError/TransactionError -> leaf errors`) with `isinstance` dispatch and `.message` access on the base `LedgerError` type, plus deep-cloning `dict[str, Account]` via `clone(...)`.
- **05-route-finder**: Least confident about `Heap[tuple[int, list[str]]]()` lexicographic ordering of nested lists and `[*path, v]` list unpacking inside a tuple argument.
- **06-table-layout**: Least confident about whether `len(str)` and `list(str)` match the Unicode scalar-value width rule across all multi-byte characters and whether `int(parts[2]) fallback 0` rejects strings with surrounding whitespace.
- **07-log-pipeline**: Least confident about coercing concrete `Stage` classes (including fieldless classes and recursive `Pipeline`) to `any Stage` in a function return type `-> any Stage raise ConfigError`, and calling a `mutable self` method on a narrowed `Pipeline | None` local variable.
- **08-file-tree**: Least confident about a self-referential mutable class (`Node` with `children: dict[str, Node] = {}`) and using `del parent.children[key]` on a `Node` obtained from a non-`mutable self` traversal helper.
- **09-rule-engine**: Least confident about returning closures (inner `def` and `lambda mutable result: ...`) that capture local `str`/`int` variables from functions with parenthesized return types `-> ((mutable EventResult) -> None) raise RuleError`, and calling stored function fields directly (`rule.action(result)`).
- **10-sqlite-tasks**: Least confident overall — `std.sqlite` is only briefly described in `agents.md`, so I am unsure whether `db.execute(t"...")` works without `_ = ...`, whether zero-interpolation `t"..."` strings and `AS`-aliased aggregate columns map to `SummaryRow` fields, and whether `with (db.transaction() or raise):` rolls back on a user-defined `BatchError`.

Wanted in Carnelian:
- wrote:    t"""SELECT ... FROM projects ...""" (multi-line SQL template string) and adjacent f-string literals across lines
  said:     not documented in agents.md (compiler not run)
  used:     single-line t"..." and f"..." strings
  why:      long SQL queries and formatted output lines are much easier to read across multiple lines in Python
- wrote:    float(n), where n is an int
  said:     not documented in agents.md whether float(int) is infallible or raises ParseError like float(str)
  used:     n * 1.0
  why:      explicit int-to-float conversion is standard in Python and avoids multiplying by 1.0
- wrote:    chr(ord(ch) + 32) or ASCII-only str.lower
  said:     ord/chr and str.isascii are not mentioned in agents.md
  used:     a top-level 26-entry ASCII_LOWER_MAP dict with .get(ch, ch)
  why:      converting ASCII A-Z without affecting non-ASCII Unicode letters is a common parsing/normalization need
- wrote:    self.adj.setdefault(u, {})[v] = Edge(weight, False)
  said:     not documented in agents.md whether subscript assignment on a setdefault return value and untyped {} argument work
  used:     explicit .get(u), None check, and typed dict creation
  why:      nested dict insertion via setdefault is concise and idiomatic in Python
- wrote:    affected = db.execute(t"UPDATE ...") or raise
  said:     agents.md does not specify whether std.sqlite Database.execute returns affected row count or None
  used:     separate db.rows[...] existence queries before UPDATE and DELETE, and bare db.execute(...) or raise
  why:      checking rows affected avoids an extra round-trip query and clarifies whether the return value must be used
- wrote:    try: count = run_batch(db, batch_lines) except BatchError as error: ... (letting SqliteError propagate via function signature)
  said:     agents.md states except clauses in try must cover every error or use or raise, which is ambiguous when one error is caught and another should propagate
  used:     an explicit `except SqliteError as error: raise error` clause
  why:      catching only domain errors while letting infrastructure errors propagate cleanly is very common
