# Notes on the Ten Carnelian Tasks

- 01-inventory: Unsure whether `int(text)` rejects Python-style underscores (e.g. `1_000`) or matches Rust's `str::parse::<i64>()`, and whether `list.sort(key=...)` works identically to `sorted(..., key=...)` on local lists.
- 02-expr-eval: Unsure whether `a | b` OR-patterns in `match` support payload wildcards like `TokenKind.Int(_) | TokenKind.Ident(_)`, so I wrote explicit per-variant `case` arms in small helper functions instead.
- 03-sales-report: Unsure whether reassigning a `T | None` variable inside `if x is None:` narrows `x` after the `if`, so I used explicit `if ... else:` branches when updating `GroupStats`.
- 04-ledger-transfer: Unsure whether `str(error)` on an empty exception subclass (like `class DuplicateAccount(AccountError): pass`) returns only the message string without a class-name prefix, and whether `clone(self.accounts)` deep-copies every `Account` inside a `dict[str, Account]`.
- 05-route-finder: Unsure whether `Heap[tuple[int, list[str]]]` is allowed (whether `list[str]` implements `Ordered`), so I used backward Dijkstra with `Heap[tuple[int, str]]` plus lexicographical simple-path reconstruction.
- 06-table-layout: Unsure whether `len(text)` on `str` is guaranteed to count Unicode scalar values everywhere (matching `list(text)` indexing), and whether `ch * n` works for arbitrary single-character strings.
- 07-log-pipeline: Unsure whether `parse_stage(...) -> any Stage` and `dict[str, any Stage]` work cleanly with `class` definitions that have no fields (e.g. `TrimStage`), and whether `ord`/`chr` are built in (so I used a constant `dict[str, str]` for ASCII lowercasing).
- 08-file-tree: Unsure whether `list[str] == list[str]` compares slices by value and whether `FsNode` recursively containing `children: dict[str, FsNode] = {}` works smoothly with `mutable self` methods.
- 09-rule-engine: Unsure whether an inner `def` closure capturing an `enum` value (`Operator`) and returning `(dict[str, str]) -> bool` can contain `try`/`except ParseError`, and whether a function type could take a `mutable` parameter for actions.
- 10-sqlite-tasks: Unsure whether `db.execute(t"...")` works with `t"..."` strings that have zero `{...}` interpolations, whether `db.rows[SummaryRow]` matches SQL columns by alias name or position, and whether `or raise` inside `try:` propagates only uncaught errors or all errors (so I caught and re-raised `SqliteError` explicitly).

Wanted in Carnelian:
- wrote:    Json.as_int(), Json.as_float(), Json.as_list(), Json.as_object()
  said:     not checked (no compiler run); agents.md only lists .get("k"), .at(0), and .as_str() on Json
  used:     exhaustive match helper functions for every Json variant
  why:      extracting typed fields from dynamic JSON is verbose without a full set of typed accessors (as in serde_json::Value)
- wrote:    Heap[tuple[int, list[str]]]()
  said:     not checked (no compiler run); agents.md only shows Heap[tuple[int, str]]() and does not say whether list[T] is Ordered
  used:     backward Dijkstra with Heap[tuple[int, str]]() and greedy lexicographical reconstruction
  why:      Python tuples with lists and Rust Vec<String> compare lexicographically, which is the direct way to tie-break shortest paths
- wrote:    case TokenKind.Int(_) | TokenKind.Ident(_) | TokenKind.Plus:
  said:     not checked (no compiler run); agents.md only shows simple a | b patterns, leaving wildcard payloads inside OR-patterns unclear
  used:     small helper functions with one case arm per enum variant
  why:      exhaustive matching without case _ becomes repetitive when 8 of 10 enum variants share one branch
- wrote:    by_region.setdefault(order.region, GroupStats()).add(order)
  said:     not checked (no compiler run); agents.md forbids passing a temporary to a mutable parameter and only shows setdefault(...).append(x)
  used:     by_region.get(order.region) with explicit if reg_stats is None / else branches
  why:      updating or inserting a counter/stats object in a dict is a very common aggregation pattern in Python and Rust (Entry::or_default)
- wrote:    def apply_action(mutable result: EventResult) stored as a closure in Rule
  said:     not checked (no compiler run); agents.md says inner functions have no mutable parameter of their own and shows no mutable in function types
  used:     an Action enum matched in a top-level apply_action(mutable result, ...) function
  why:      compiling both predicates and actions into closures is natural in a rule engine when actions mutate an accumulator
- wrote:    try: count = run_batch(db, batch_entries) with only except TrackerError (and SqliteError propagating)
  said:     not checked (no compiler run); agents.md requires except clauses to cover all errors or adding or raise, leaving partial catch inside try unclear
  used:     except TrackerError and an explicit except SqliteError as error: raise error
  why:      in both Python and Rust, handling domain errors locally while letting infrastructure errors (like SqliteError) propagate is standard
