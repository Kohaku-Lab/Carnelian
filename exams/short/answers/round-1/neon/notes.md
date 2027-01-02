# Notes

## Per-Task Uncertainties

- `01-inventory`: Whether `int(text)` in Carnelian accepts leading/trailing whitespace or underscores like Python, so I validated ASCII base-10 digits explicitly before calling `int(text)`.
- `02-expr-eval`: Whether `//` and `%` on negative integers follow Python floor division or Rust truncating division, and whether `match` supports `|` OR-patterns, so I wrote explicit truncating division/modulo helpers and expanded every `Token` match arm.
- `03-sales-report`: Whether `Json.Object(fields)` and `Json.List(items)` destructure directly to `dict[str, Json]` and `list[Json]`, and how `isfinite` is checked without an explicit `std.math.isfinite` entry in the guide.
- `04-ledger-transfer`: Whether `str(err)` on a multi-level fieldless `Exception` subclass (`LedgerError` -> `AccountError` -> `DuplicateAccount`) returns only the message string without a class-name prefix.
- `05-route-finder`: Whether `std.collections.Heap` accepts custom classes with `__lt__` (or `tuple[int, str]`) under Rust `Ord` bounds, so I implemented small explicit binary min-heaps (`RouteHeap` and `CostHeap`).
- `06-table-layout`: Whether `str * int` (string repetition) and `list` slicing (`chars[start:end]`) are supported, so I used list comprehensions with `"".join(...)`.
- `07-log-pipeline`: Whether zero-field classes implementing a trait (`class TrimStage(Stage):`) construct with `TrimStage()`, and whether `str.strip(" \t")` accepts a character-set argument.
- `08-file-tree`: Whether removing a key from a `dict` uses `del d[k]` or `d.pop(k)` (and whether `dict.pop` returns `V` or `V | None`), so I rebuilt the child dict without the removed key.
- `09-rule-engine`: Whether a `class` field can hold a closure type like `(dict[str, str]) -> bool` alongside automatic `==` / `clone`, and whether `None`-narrowing works across `and` (`num is not None and num > target`), so I used `Condition`/`Action` enums and explicit `if x is None: return`.
- `10-sqlite-tasks`: What the return type name of `std.sqlite.connect` is (not named in the guide, preventing passing `db` to helper functions), and whether `db.execute` accepts zero-placeholder `t"..."` template strings as statements.

```text
Wanted in Carnelian:
- wrote:    case Token.Plus(col) | Token.Minus(col):
  said:     not documented in agents.md (compiler not run)
  used:     separate match arms and small helper functions for token groups
  why:      parsers routinely group multiple enum variants in one match branch

- wrote:    " " * pad
  said:     not documented in agents.md (compiler not run)
  used:     "".join([" " for _ in range(pad)])
  why:      repeating a padding or border character is standard in Python table and tree formatting

- wrote:    del d[key]  /  d.pop(key)
  said:     not documented in agents.md (compiler not run)
  used:     rebuilding the dict in a loop excluding key
  why:      deleting an entry from a dict is needed for RM/MV/RENAME in a file tree and REMOVE in a rule engine

- wrote:    text.strip(" \t")  and  chars[start:end]
  said:     not documented in agents.md (compiler not run)
  used:     explicit loops over list(text) with a slice_chars helper
  why:      stripping specific ASCII whitespace (without touching Unicode whitespace) and slicing character lists are basic parser/text tasks

- wrote:    def run_query(mutable db: Connection, ...):
  said:     connect()'s return type name is not shown in agents.md (compiler not run)
  used:     keeping all db.execute / db.rows calls directly inside main()
  why:      modularizing SQLite command handlers into typed helper functions requires knowing the connection type name

- wrote:    isfinite(x) from std.math
  said:     not listed under std.math in agents.md (compiler not run)
  used:     x == x and x >= 0.0 and x < inf
  why:      validating finite JSON numbers is clearer and less error-prone with isfinite()

- wrote:    1 <= priority <= 5
  said:     chained comparisons not shown in agents.md (compiler not run)
  used:     priority >= 1 and priority <= 5
  why:      range checks read much more naturally with Python's chained comparisons

- wrote:    num is not None and num > target
  said:     narrowing across `and` not shown in agents.md (compiler not run)
  used:     explicit `if num is None: return False` before `return num > target`
  why:      short-circuit narrowing in boolean expressions avoids repetitive guard blocks
```
