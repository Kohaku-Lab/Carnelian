# One-pass review

I reread the ten programs and reviewed the guide's checklist manually. I did not run a compiler, formatter, checker or the examples. The wishes below are not compiler diagnostics.

- 01-inventory: I assumed `int(text)` supplies the intended base-10 syntax, including a leading plus sign; `split()` may accept more than ASCII whitespace.
- 02-expr-eval: I treated malformed SET headers as statement errors before scanning the expression, and the overflow guarantee as covering unsigned literals too.
- 03-sales-report: I assumed `Json.Int` excludes booleans and `1.0`; I don't know how `parse` handles numbers outside finite float range.
- 04-ledger-transfer: I assumed a fieldless error caught through its grandparent retains its leaf type and `str(error)` is just its message.
- 05-route-finder: I relied on tuple ordering in `Heap` and marking stations on DFS pop to resolve ties even through zero-cost cycles.
- 06-table-layout: I interpreted one final newline as a line terminator, not an additional empty row; a second one represents an empty row.
- 07-log-pipeline: I assumed a `Pipeline` can itself be stored as `any Stage` in another pipeline and reused without copying state.
- 08-file-tree: For a missing nested target, I reported the first missing or non-directory component even outside CREATE and MKDIR.
- 09-rule-engine: I assumed returned predicates keep captured strings and numbers after registration, and sorting keeps the original rule objects.
- 10-sqlite-tasks: I assumed `db: Database` suffices for SQL writes and that a domain error propagated through the transaction block triggers rollback.

Wanted in Carnelian:
- wrote:    `type(error).__name__` for a caught LedgerError
  said:     No check run; the guide shows `isinstance`, not how to retrieve the concrete error name.
  used:     An `isinstance` chain and the corresponding literal names.
  why:      The ledger's diagnostic names are exactly the subclass names; spelling them twice risks drift.
- wrote:    `text.to_ascii_lowercase()`
  said:     No check run; the guide describes Python string methods, and `lower()` also changes non-ASCII letters.
  used:     Lowercase only characters between `A` and `Z` and join the results.
  why:      The pipeline needs Rust's ASCII-only conversion while preserving all other characters.
- wrote:    `db.exists(t"SELECT 1 FROM projects WHERE name = {name}") or raise`
  said:     No check run; the SQLite examples show typed rows but not an existence query returning a boolean.
  used:     `db.rows[KeyRow]` and a length test for both project and task lookups.
  why:      Validation needs only presence, not a row class or a list of results.
