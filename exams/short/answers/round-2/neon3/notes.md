# Notes on Carnelian Tasks

- `01-inventory`: Whether `int(text)` accepts Python-style underscores (`1_000`) or non-ASCII digits (`²`), so I guarded base-10 integer parsing with an explicit ASCII digit check.
- `02-expr-eval`: Whether multi-line parenthesized OR-patterns (`case (A | B):`) are accepted by the parser, so I kept enum OR-patterns unparenthesized on a single line.
- `03-sales-report`: Whether `Json.Int` vs `Json.Float` always separates JSON `2` from `2.0`, and whether reassigning a `T | None` variable inside `if x is None:` narrows `x` after the `if`, so I used `if ... else:` and early-return narrowing.
- `04-ledger-transfer`: Whether `str(error)` on a fieldless `Exception` subclass returns only the message (without the class name prefix) and whether `clone(dict[str, Account])` deep-copies every `Account` value inside the dict.
- `05-route-finder`: Whether `std.collections.Heap` supports `tuple[int, list[str]]` or a user class defining `__lt__`, so I used `Heap[tuple[int, str]]()` for `REACHABLE` and a small custom `RouteHeap` for lexicographic path tie-breaking in `ROUTE`.
- `06-table-layout`: Whether `str.splitlines()` and `len(s)` match UTF-8 `\n`-delimited lines and Unicode scalar counts in every edge case (such as trailing empty lines), and whether an uninitialized type annotation (`align: Alignment`) before `match` is permitted, so I extracted a helper function instead.
- `07-log-pipeline`: Whether a class without fields (`class TrimStage(Stage):`) can implement a trait and coerce to `any Stage` when returned from a function typed `-> any Stage`.
- `08-file-tree`: Whether calling a non-`mutable` lookup method (`resolve_parent_dir`, `find_node`) inside a `mutable self` method allows mutating the returned shared `FsNode`, and whether `FileTree` field defaults allow constructor calls (I moved construction into `main()`).
- `09-rule-engine`: Whether returning an inner function capturing outer parameters (`-> ((dict[str, str]) -> bool)`) works with `raise RuleError` on the outer function, and whether `set()` is allowed as a class field default (I passed `set()` explicitly instead).
- `10-sqlite-tasks`: Whether `db.execute(t"...")` returns a value that would trigger unused-expression warnings (I followed `agents.md`'s statement form), and whether raising a custom `BatchAbort` inside `with (db.transaction() or raise):` rolls back while allowing `except BatchAbort` outside the `with`.

Wanted in Carnelian:
- wrote:    Heap[tuple[int, list[str]]]() or Heap[RouteState]() with __lt__
  said:     not run (compiler forbidden); agents.md only documents Heap[tuple[int, str]]() and does not state whether list[T] is Ordered or whether Heap uses __lt__
  used:     a custom binary min-heap class RouteHeap comparing RouteState paths element by element
  why:      lexicographic shortest-path tie-breaking is a standard priority-queue task in both Python (heapq) and Rust (BinaryHeap + Ord)
- wrote:    action: (mutable EventResult) -> None with an inner function taking mutable result
  said:     not run (compiler forbidden); agents.md states inner functions have no mutable parameter of their own and shows no mutable in function types
  used:     an Action enum with a top-level apply_action(rule_name, action, mutable result) function
  why:      rule engines naturally compile both predicates and mutating actions into first-class closures
- wrote:    if let TokenKind.RParen = closing.kind (or single-variant enum test without listing every other variant)
  said:     not run (compiler forbidden); agents.md requires exhaustive match on enums and advises against case _
  used:     explicit OR-patterns listing all remaining 7-9 enum variants in each parser match
  why:      recursive-descent parsers and JSON extractors frequently test for one expected variant and reject all others
- wrote:    by_region.setdefault(order.region, GroupStats()).add(order.quantity, amount)
  said:     not run (compiler forbidden); agents.md shows setdefault(key, []) but does not say whether the default is evaluated eagerly or whether chaining a mutable method on the result is allowed
  used:     reg_stats = by_region.get(order.region) followed by if reg_stats is None / else branches
  why:      grouping into accumulator objects is one of the most common dictionary patterns in Python and Rust (Entry::or_default)
- wrote:    error.message on a fieldless Exception subclass
  said:     not run (compiler forbidden); agents.md states fieldless error classes take a message, but does not name the field or confirm str(error) formatting
  used:     str(error) and f"{error}"
  why:      custom error formatting often needs the raw error message separately from any class name prefix
