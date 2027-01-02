# Task: Build an Interpreter for the `Pebble` Programming Language

Write a command-line interpreter for **Pebble**, a small dynamically typed scripting language. Your program must accept a path to a `.pbl` source file as its sole positional CLI argument, execute it, print program output to `stdout`, and exit with code `0`. On any syntax or runtime error (or missing file), print a diagnostic to `stderr` containing `line <N>` (the 1-based source line number for language errors) and exit non-zero.

## Lexical Structure

- Line comments begin with `#` and run to end of line.
- Statements are separated by newlines or `;` (blank lines and extra `;` are ignored). Newlines are ignored inside `(...)`, `[...]`, and immediately before `{` or `else`.
- Identifiers: `[A-Za-z_][A-Za-z0-9_]*`. Keywords: `let`, `fn`, `if`, `else`, `while`, `return`, `true`, `false`, `null`, `and`, `or`, `not`.
- Integers: unsigned decimal digits `[0-9]+` (all arithmetic uses 64-bit signed integers).
- Strings: single-line `"..."` supporting escapes `\n`, `\t`, `\r`, `\"`, `\\`. Unterminated strings or invalid escapes are syntax errors on that line.

## Values, Operators & Formatting

Types are `int` (64-bit signed), `str`, `bool`, `null`, `list`, and `fn`.

- Precedence (low to high): `or` → `and` → `not` → `== != < <= > >=` → `+ -` → `* / %` → unary `-` → postfix calls `f(...)` and indexing `x[i]`.
- `+` adds `int+int`, concatenates `str+str`, or returns a new concatenated `list+list`. `-`, `*`, `/`, `%` require `int` operands. `/` truncates toward zero; `%` satisfies `a == (a / b) * b + (a % b)`. Division or modulo by zero is a runtime error.
- `==` and `!=` accept any two values (different types are unequal; lists compare element-wise recursively; functions compare by identity). `< <= > >=` accept `(int, int)` or `(str, str)`.
- `not`, `and`, `or`, `if`, and `while` strictly require `bool` operands/conditions (no implicit truthiness); `and` and `or` short-circuit on the left operand.
- `seq[i]` indexes a `list` (element) or `str` (1-character `str`) for `0 <= i < len(seq)`. Out-of-bounds or negative indexes are runtime errors. `list_expr[i] = val` mutates a list in place.
- Formatting (`print` and `str`): `int` in decimal, `true`/`false`, `null`, `<fn>` for functions, raw text for top-level `str`, and `[a, b]` for lists (strings nested inside lists are double-quoted with `\"`, `\\`, `\n`, `\t`, `\r` escaped).

## Statements, Scoping & Closures

- `let x = expr` declares `x` in the current block scope (error if already declared in the same block; shadows outer blocks).
- `x = expr` assigns the nearest enclosing binding of `x` (error if undeclared).
- `if cond { ... } else if cond2 { ... } else { ... }` and `while cond { ... }` each run their `{ ... }` body in a fresh block scope per execution.
- `fn name(p1, p2) { ... }` declares `name` in the current block; `fn(p1, p2) { ... }` is an anonymous function expression. Duplicate parameter names are errors.
- Functions capture their lexical environment by reference, supporting closures with shared mutable state, recursion, and mutual recursion.
- `return expr` or bare `return` (returns `null`) exits the innermost function; top-level `return` is an error. Falling off the end of a function returns `null`.

## Built-in Functions

- `print(v1, ...)`: prints values separated by single spaces plus `\n`, returns `null`.
- `len(x)`: character length of `str` or element count of `list`.
- `push(xs, v)`: appends `v` to `list` `xs` in place, returns `null`.
- `pop(xs)`: removes and returns last element of `list` `xs` (error if empty).
- `str(v)`: formats `v` to `str`.
- `int(x)`: returns `int` unchanged, or parses exact `^-?[0-9]+$` `str` within 64-bit signed range (error otherwise).
- `slice(seq, start, end)`: returns sublist/substring for `0 <= start <= end <= len(seq)` (error otherwise).

See `given/examples/` for sample programs and expected outputs.
