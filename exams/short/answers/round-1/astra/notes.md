Manual review only. No compiler, formatter, checker or programs run. The `said` entries below refer to the guide, not diagnostics.

- 01-inventory: I assumed `int(text)` accepts signed decimal input and rejects mixed digits and letters; `split()` might recognize more than ASCII whitespace.
- 02-expr-eval: I wasn't sure of the rounding rule for signed `//`, so I used Rust for just the truncating quotient.
- 03-sales-report: I inferred that `Json.Object` holds a `dict[str, Json]` and `Json.List` holds a `list[Json]`; the guide names the variants but not their payloads.
- 04-ledger-transfer: I assumed `clone(ledger)` reaches through the dictionary to copy the accounts, not just the dictionary entries.
- 05-route-finder: I assumed `Heap[tuple[int, str]]` supports lexicographically ordered pairs and `pop()` narrows after the `None` branch breaks.
- 06-table-layout: I assumed `splitlines()` keeps interior empty rows and `split("\t")` keeps trailing empty cells.
- 07-log-pipeline: I assumed `strip`, `lstrip` and `rstrip` accept a character set, and `partition` returns the same three strings as Python.
- 08-file-tree: I interpreted failed path traversal as reporting the first missing or non-directory component for lookups as well as creation.
- 09-rule-engine: I assumed sorting dictionary values preserves the identity of each rule, so hit counts persist in `STATS`.
- 10-sqlite-tasks: I assumed `execute` has a discardable result, constant SQL accepts the `t` prefix, and `rows[T]` maps aliases to fields on ordinary classes.

Wanted in Carnelian:
- wrote:    f"{text:>{width}}"
  said:     the guide explicitly excludes a width in braces
  used:     calculated the gap and repeated a space on the appropriate side
  why:      column widths are known only after every cell is wrapped
- wrote:    text.to_ascii_lowercase()
  said:     the guide describes Python string methods, not an ASCII-only lowercase method
  used:     a one-expression Rust body
  why:      lowercasing an entire Unicode string would also change non-ASCII letters
- wrote:    trunc_div(a, b)
  said:     no integer quotient with specified rounding toward zero was listed
  used:     a small Rust body after checking for zero in Carnelian
  why:      the formula language needs exact signed 64-bit division without going through a float
- wrote:    def project_exists(db: Connection, name: str) -> bool raise SqliteError:
  said:     the guide gives the connect call but not the connection type name
  used:     inferred the connection type in main and passed typed rows to display functions
  why:      several commands need exactly the same existence query
