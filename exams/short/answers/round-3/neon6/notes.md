# Task Confidence Notes

- `01-inventory`: Least confident about whether `self.get_item(sku)` (taking non-`mutable self`) returning a shared `Item` permits mutating `item.stock += qty` inside `execute(mutable self, ...)`, and whether `int(parts[2]) or raise InventoryError(...)` cleanly wraps `ParseError`.
- `02-expr-eval`: Least confident about whether `break` inside a `case _:` arm of `match` breaks the enclosing `while True:` loop and whether `"".join(chars[begin:pos])` works directly on a `list[str]` slice.
- `03-sales-report`: Least confident about whether `float(n)` on an `int` is infallible (without `or raise`) and whether `Json` variant destructuring (`Json.Object`, `Json.List`, `Json.Int`, `Json.Float`, `Json.Text`) matches `std.json` exactly.
- `04-ledger-transfer`: Least confident about multi-level exception inheritance (`DuplicateAccount -> AccountError -> LedgerError -> Exception`) preserving `.message` on `LedgerError`, working with `isinstance(error, SubClass)`, and `clone(ledger.accounts)` deep-copying a `dict[str, Account]`.
- `05-route-finder`: Least confident about whether `self.edges.setdefault(u, {})` infers the empty dict type from `dict[str, dict[str, Edge]]` and whether `Heap[tuple[int, list[str]]]()` plus `sorted` compare nested tuples and lists lexicographically without a custom `key=`.
- `06-table-layout`: Least confident about whether `len(str)` counts Unicode scalar values (rather than UTF-8 bytes) consistently with character indexing and whether `max([len(cell) for cell in wrapped_row])` works on a list comprehension directly.
- `07-log-pipeline`: Least confident about coercing concrete `Stage` classes (including fieldless classes and `Pipeline` retrieved from `dict[str, Pipeline]`) into `any Stage` on function return (`-> any Stage raise ConfigError`) and `list[any Stage].append(...)`.
- `08-file-tree`: Least confident about recursive `class Node` with `children: dict[str, Node] = {}` combined with nested recursive closures (`walk`) mutating an outer `list[str]` and `del parent.children[...]` on a node returned from a non-`mutable` helper method.
- `09-rule-engine`: Least confident about returning inner `def` functions and `lambda mutable res:` closures for fields typed `(dict[str, str]) -> bool` and `(mutable EvalResult) -> None`, including the parenthesized signature `-> ((dict[str, str]) -> bool) raise RuleError`.
- `10-sqlite-tasks`: Least confident overall—specifically whether `db: Database` (without `mutable`) allows `db.execute` and `db.transaction()`, whether `db.execute(...) or raise` is accepted without `_ =`, whether `db.rows[SummaryRow](t"...")` maps SQL `AS` aliases and `COALESCE(SUM(...), 0)` / `COUNT(...)` to `int` fields, and whether raising `BatchError` out of `with (db.transaction() or raise):` rolls back as expected.

Wanted in Carnelian:
- wrote:    t"""SELECT ... FROM ...""" (multi-line SQL template string) and implicit adjacent f-strings across lines
  said:     not documented in agents.md (only single-line t"..." and f"..." are shown; not compiled)
  used:     single-line t"..." and single-line f"..." strings
  why:      complex SQL queries and long formatted output lines are much easier to read when wrapped across lines
- wrote:    try: apply_mutation(db, parts, True) catching only TaskError while letting SqliteError propagate to the caller
  said:     agents.md requires except clauses in try to cover every error the call can raise (not compiled)
  used:     explicit `except SqliteError as error: raise error` alongside `except TaskError as error:`
  why:      when a call raises two error types and only one should be caught or wrapped, re-raising the other manually adds boilerplate
- wrote:    db.scalar[int](t"SELECT COUNT(*) FROM projects WHERE name = {name}") or db.one[TaskRow](...)
  said:     not documented in agents.md (only db.execute and db.rows[T] are listed; not compiled)
  used:     a single-field wrapper class `NameRow` with `len(db.rows[NameRow](...)) > 0`
  why:      existence checks and single-value SQL queries are common and should not require defining a dedicated row class
- wrote:    doc.as_object(), raw.as_list(), or `if case Json.Object(entries) = doc:`
  said:     not documented in agents.md (only .get, .at, and .as_str are listed for Json; not compiled)
  used:     small `as_object` / `as_list` helper functions wrapping `match`
  why:      unwrapping one enum variant with an early return on mismatch is a frequent pattern when validating JSON
- wrote:    `tags: set[str] = set()` as a class field default and `EvalResult(0, set(), [])` directly
  said:     not documented in agents.md (only `= []` and `= {}` are shown as per-instance defaults; not compiled)
  used:     explicitly typed locals `empty_tags: set[str] = set()` and `empty_alerts: list[str] = []` passed into the constructor
  why:      `set()` is expected to behave the same as `[]` and `{}` for class defaults and typed constructor arguments
