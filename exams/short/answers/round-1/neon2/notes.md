# Notes per Task

- `01-inventory`: Uncertain whether `int("+5")` or `int("1_000")` matches Python or Rust `i64::from_str`, so I validated digits explicitly before calling `int()`.
- `02-expr-eval`: Uncertain whether `!=` works on an enum that mixes unit variants and data-carrying variants (`TokenKind.End` vs `TokenKind.Int(int)`), and whether `rust: a / b` needs an explicit return or semicolon-free expression (followed `agents.md`'s `format!("{n:x}")` example).
- `03-sales-report`: Uncertain whether `float(n)` on an `int` exists without raising `ParseError`, so I wrote `n * 1.0` instead, and whether `set()` is the exact empty-set literal alongside `seen_ids: set[str] = set()`.
- `04-ledger-transfer`: Uncertain whether three-level exception inheritance (`Exception -> LedgerError -> AccountError -> DuplicateAccount`) supports catching leaf subclasses before parent classes in `try/except`, and whether `str(err)` on a fieldless subclass prints only the message without the class name.
- `05-route-finder`: Uncertain whether `list[str]` implements `Ordered` for `Heap[tuple[int, list[str]]]`, so I used `Heap[tuple[int, int, str]]()` with a version counter and an explicit `path_less` helper.
- `06-table-layout`: Uncertain whether `len(text)` on `str` always counts Unicode scalar values in `O(n)` as implied by "Indexes count characters", and whether `list(word)` produces `list[str]` of single-character strings.
- `07-log-pipeline`: Uncertain whether a class with no fields (`TrimStage`, `LowerStage`, `DedupStage`) implementing a `trait` can be instantiated with `TrimStage()` and returned directly from a function returning `any Stage`.
- `08-file-tree`: Uncertain whether a non-mutating lookup method (`resolve_existing(self, ...) -> Node`) can return a shared `Node` whose fields are then mutated by a `mutable self` caller (`resize`, `mv`, `rename`), based on the `weakest` example in `agents.md`.
- `09-rule-engine`: Uncertain whether a returned inner function capturing `str` parameters copies them cleanly without `own str`, and whether function types can take `mutable` parameters (so I modeled actions with `enum Action` instead).
- `10-sqlite-tasks`: Uncertain whether `with (db.transaction() or raise):` rolls back on a user-defined `CommandError` leaving the block (not just `SqliteError`), and whether SQL column aliases (`AS open_cnt`) bind by field name to `SummaryRow`.

Wanted in Carnelian:
- wrote:    truncating integer division `a // b` toward zero
  said:     not in the language per agents.md (`//` rounds down like Python)
  used:     a `trunc_div(a: int, b: int) -> int` helper with a `rust:` body (`a / b`)
  why:      C/Rust-style truncating division and remainder for the expression evaluator (`02-expr-eval`)
- wrote:    raw.startswith(("+", "-"))
  said:     tuple of prefixes is not supported per agents.md
  used:     raw.startswith("-") or raw.startswith("+")
  why:      checking optional sign prefix when parsing strict base-10 integers across tasks
- wrote:    float(n)
  said:     not documented for `int` in agents.md (only `float(text)` raising `ParseError` is shown)
  used:     n * 1.0
  why:      converting an `int` count or JSON `Int` into `float` for division and revenue calculation (`03-sales-report`)
- wrote:    action: (mutable EventOutcome) -> ...
  said:     `mutable` in function types is not shown in agents.md
  used:     `enum Action` dispatched via `match`
  why:      storing compiled rule actions alongside compiled predicate closures (`09-rule-engine`)
- wrote:    Heap[tuple[int, list[str]]]()
  said:     unclear from agents.md whether `list[str]` satisfies `Ordered`
  used:     `Heap[tuple[int, int, str]]()` with a `latest_ver` dict and a custom `path_less` function
  why:      lexicographical shortest-path tie-breaking in Dijkstra's algorithm (`05-route-finder`)
- wrote:    adjacent multi-line f-string literals inside parentheses
  said:     not shown in agents.md
  used:     single-line f-strings
  why:      formatting long report lines cleanly without exceeding line width (`01-inventory`, `03-sales-report`, `04-ledger-transfer`, `10-sqlite-tasks`)
