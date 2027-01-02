# Carnelian Development Notes (`logpulse`)

Notes kept while building `logpulse` in Carnelian: compiler rejections, surprises, workarounds, and documentation gaps.

---

## 1. `in` / `not in` on homogeneous tuples
- **Code**: `if month in (1, 3, 5, 7, 8, 10, 12):` and `if subcmd not in ("summary", "errors", "timeline", "search"):`
- **Message**: ``type: `in` looks into a list, a dict, a set or a str, and not tuple[...]``
- **Fix**: Changed tuples to list literals `[...]`.
- **Assessment**: Compiler shouldn't block (for homogeneous tuples). In Python, `x in (a, b, c)` is standard idiomatic membership testing against a small constant set of values. `agents.md` didn't mention that tuples don't support `in`.

## 2. Multiline arm in `match` expression (`return match ...:`)
- **Code**:
  ```python
  return match config.command:
      case Command.Summary:
          _render_summary(scan, config.output_format)
  ```
- **Message**: `syntax: a value is missing behind the case` / `= write it on the same line: case 1: "one"`
- **Fix**: Rewrote as a `match` statement with `return` in each indented arm.
- **Assessment**: Compiler shouldn't block (or at least should allow an indented expression on the next line when the pattern + expression exceeds line length). `agents.md` showed single-line arms for `return match` but didn't warn that next-line expressions are a syntax error.

## 3. `exit_now(code)` not treated as diverging in definite-assignment check
- **Code**:
  ```python
  try:
      output = run_cli(args())
  except InputError as err:
      eprint(f"error: {err}")
      exit_now(1)
  if output is not None:
      print(output)
  ```
- **Message**: ``type: `output` has a value only on some of the ways that lead here``
- **Fix**: Added `return` after each `exit_now(...)`.
- **Assessment**: Compiler shouldn't block. `std.env.exit_now` explicitly "ends the process at once", so control flow can never fall through past it. Treating `exit_now` as diverging (`!` / never returns) would avoid dead `return` statements after `exit_now`.

## 4. `std.regex` fails Rust compilation in a Cargo project (`regex::Regex: Apart` not satisfied)
- **Code**: `from std.regex import RegexError, parse_regex` and `regex = parse_regex(pattern)` in a Cargo project (`carnelian new logpulse` + `cargo add regex`).
- **Message**: `carnelian check` passed with 0 errors, but `carnelian cargo build` failed in generated `carnelian.rs` inside `std.regex`:
  `error[E0277]: the trait bound regex::Regex: Apart is not satisfied` at `_regex: carnelian_std::Apart::apart_in(&self._regex, copies)`.
- **Fix**: Switched from `std.regex` to `from rust.regex import Error as RegexError, Regex` and `Regex(pattern)` (which works cleanly).
- **Assessment**: Carnelian compiler/stdlib bug. `docs/library/text.md` explicitly instructs `In a Cargo project run cargo add regex` and `Use parse_regex for patterns supplied by users`, yet `std.regex`'s generated `Apart` implementation fails to compile against `regex::Regex`.

## 5. `std.datetime` panics whenever more than one `test_*` function runs under `cargo test`
- **Code**: Two `test_*` functions in `parser.crn` that both invoke `std.datetime.DateTime` / `Date`, run with `carnelian cargo test` (even with `-- --test-threads=1`).
- **Message**: Runtime panic in the second test thread inside generated `std.datetime` (`_DAYS_IN_MONTH`):
  `this constant belongs to another thread; use a function that makes a fresh value instead`
- **Fix**: Combined the two `std.datetime`-using unit tests into a single `test_parser()` function so all `std.datetime` calls in `cargo test` stay on one thread (the CLI binary itself is single-threaded, so runtime behavior is unaffected).
- **Assessment**: Carnelian stdlib/compiler bug. `std.datetime` stores `_DAYS_IN_MONTH` (and `_WEEKDAYS_SHORT`, etc.) as module-level `list` constants, which compile to `thread_local!` with a single-thread `OWNER` panic guard. Because Rust's test harness spawns a fresh thread for each `#[test]` (even with `--test-threads=1`), having two or more `test_*` functions that use `std.datetime` always panics under `cargo test`.
