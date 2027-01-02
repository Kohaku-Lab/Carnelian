# Notes

## Per-Task Uncertainties

- **01-inventory**: Unsure whether `int(s)` trims whitespace or accepts underscores like Python's `int()`, and whether mutating an object returned by a non-`mutable` `self` helper method is allowed, so I wrote an explicit base-10 check and marked `get_item` as `mutable self`.
- **02-expr-eval**: Unsure whether `str.chars()` returns a `list[str]` or an `Iterator[str]`, and whether `while True:` ending with `return` inside `match` satisfies return-path analysis, so I used `[ch for ch in line]` and `break` + `return`.
- **03-sales-report**: Unsure whether `Json.as_float()` accepts `Json.Int` and whether `list(d.values())` is accepted by `list(...)`, so I pattern-matched `Json` variants directly and used list comprehensions over `.values()`.
- **04-ledger-transfer**: Unsure whether multi-level `Exception` subclasses with no fields inherit the built-in message constructor cleanly alongside subclasses with fields, so I gave `LedgerError` explicit `error_name: str` and `detail: str` fields inherited by all subclasses.
- **05-route-finder**: Unsure whether `Heap[RouteState]()` works with a user class implementing `__lt__`/`__le__` that compares `list[str]` fields directly (as well as `Heap[tuple[int, str]]()`).
- **06-table-layout**: Unsure whether `str.splitlines()` matches Python's behavior on empty input and trailing newlines, and whether `str.strip()` takes a custom character set argument.
- **07-log-pipeline**: Unsure whether concrete classes with zero fields (`TrimStage`, `LowerStage`, `DedupStage`) implementing a `trait` can be constructed with `TrimStage()` and returned directly as `-> any Stage`.
- **08-file-tree**: Unsure whether mutating a dict stored inside an `enum` variant works smoothly with `mutable` parameters, so I used a `class FsNode` with a `NodeKind` enum tag instead of a recursive data-carrying enum.
- **09-rule-engine**: Unsure whether calling a function stored in a class field directly as `rule.predicate(fields)` might be parsed as a method call, so I bound `pred = rule.predicate` first before calling `pred(fields)`.
- **10-sqlite-tasks**: Unsure whether `Database` is exported from `std.sqlite` for type annotations, whether `Database.execute`/`rows`/`transaction` take `mutable self`, and whether `t"""..."""` with no holes infers `Template[any SqlValue | None]` in `db.execute` and `db.rows[T]` calls.

## Pages Read

- `README.md`
- `docs/start/first-program.md`
- `docs/start/from-python.md`
- `docs/start/limits.md`
- `docs/language/README.md`
- `docs/language/values.md`
- `docs/language/texts.md`
- `docs/language/collections.md`
- `docs/language/control-flow.md`
- `docs/language/functions.md`
- `docs/language/errors.md`
- `docs/language/matching.md`
- `docs/language/classes.md`
- `docs/language/objects.md`
- `docs/language/sharing.md`
- `docs/language/abstractions.md`
- `docs/language/files.md`
- `docs/language/iterators.md`
- `docs/language/grammar.md`
- `docs/library/README.md`
- `docs/library/data.md`
- `docs/library/numbers.md`
- `docs/library/text.md`
- `docs/library/system.md`
- `docs/library/time.md`

## Wanted in Carnelian:

- **Chained assignment targets like `self.items[sku] = ...`**: Used a local alias (`items = self.items; items[sku] = ...`) instead, because `grammar.md` defines `target` as only `NAME`, `NAME "." NAME`, or `NAME "[" ... "]"`, not `NAME "." NAME "[" ... "]"`.
- **Callbacks with `mutable` parameters (e.g., `(mutable EventOutcome)`)**: Used an `enum Action` with an `apply(self, mutable outcome: EventOutcome)` method alongside closure predicates in `09-rule-engine`, because `abstractions.md` and `grammar.md` disallow `mutable` in callback types.
- **Constructing or matching `str.strip(" \t")` / `str.split(" ", 1)`**: Wrote explicit ASCII whitespace helpers (`strip_ascii_ws`, `rstrip_ascii_ws`) and imported `std.text.split_once`, because the docs did not specify whether `strip` accepts a character-set argument or `split` accepts a `maxsplit` argument.
- **Direct field-function call clarity (`rule.predicate(fields)`)**: Bound `pred = rule.predicate` before calling `pred(fields)`, because the docs did not state whether `obj.field(arg)` invokes a callable field or only looks up methods.
- **Documented return type of `str.chars()` and `str.splitlines()`**: Used `[ch for ch in text]` instead of `text.chars()`, because `texts.md` lists `chars` in a table without stating whether it returns a `list[str]` or an `Iterator[str]`.
- **Documented constructor/mutability signatures for `std.sqlite.Database` and `ParseError`**: Marked all SQLite helper parameters `mutable db: Database` and avoided constructing `ParseError` manually, because `docs/library/data.md` did not state whether `Database` methods require `mutable self` or show `Database` in the `import` line.
- **Truncating integer division operator or helper**: Implemented `trunc_div` on top of floor division `//` and `%` in `02-expr-eval`, because `//` floors toward negative infinity and no truncating integer division helper was listed in `std.math`.
