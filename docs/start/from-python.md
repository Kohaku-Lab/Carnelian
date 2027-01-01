# Coming from Python

Most of what you know holds: indentation, `for`, `if`, comprehensions, f-strings, classes, `with`, `try`. Two names for one list
are one list, as in Python. This page has what differs.

`a is b` asks whether two names refer to the [same object](../language/values.md#the-same-object). Use `is None` to test for
absence. Numbers, strings and other values have no identity here: write `n == 1`, and `if ready:` for a bool.

## What does not compile

Some programs that Python runs are refused here, because they can surprise a reader. The message offers the repair.

A function that changes what it is given has to say so:

```python
# Refused: the list of the caller would change.
def best(scores: list[float], count: int) -> list[float]:
    scores.sort(reverse=True)
    return scores[:count]
```

```text
refused.crn:3:5: type: `scores` belongs to the caller, who would see the change
  |
3 |     scores.sort(reverse=True)
  |     ^^^^^^^^^^^^^^^^^^^^^^^^^
  = say so in the first line: mutable scores: list[float]
  = change one of your own:   own = clone(scores)
```

A call that can fail has to say what happens then:

```python
# Refused: the file may not be there.
def first_line(path: str) -> str:
    return read_text(path).split("\n")[0]
```

```text
refused.crn:3:12: error: this may raise `IoError`, and nothing says what happens then
  |
3 |     return read_text(path).split("\n")[0]
  |            ^^^^^^^^^^^^^^^
  = pass it on to the caller:   read_text(path) or raise
  = raise an error of your own: read_text(path) or raise SomeError(...)
  = use another value instead:  read_text(path) fallback ""
  = end the program there:      read_text(path) or stop
```

These are refused as well:

- a `match` that leaves out a case
- a name that gets a value of another type later: `n = 1`, then `n = "one"`
- a use of something that may be `None`, before a check
- a parameter without a type
- a line such as `sorted(xs)`, which makes a value and drops it

## What does something else

| When you write… | Carnelian's rule |
|---|---|
| `n = 1` | `n` stays a 64-bit `int`. For larger values start with `bigint(1)`. |
| `items: list[int] = []` as a default | Each call or object gets its own list. |
| `class Child(Base):` | Inherited constants are in scope. Class constants take priority over file constants. |
| `ticket: Ticket` | The parameter takes a `Ticket` or a subclass. `own Ticket` takes exactly a `Ticket`. |
| `fs.append(lambda: i)` in a loop | Each function remembers its own iteration's `i`. |
| `p = next(g)` then `g = (x for x in g if x % p != 0)` in a loop | Each expression remembers its own iteration's `p`. Outside the loop, rebinding a name used in a delayed calculation is an error. Use a separate name to keep its value. |
| `match value:` | Every alternative needs a case. A guard alone does not cover a case. |
| `items = {3, 1, 2}` | Iteration preserves insertion order. |
| `def f(xs: list[int]):` | `f` cannot change `xs`. Write `mutable xs` if it should. |
| `except Exception:` | Catches declared errors, not stops such as division by zero. |
| `assert ok` | Assertions run even in optimized builds, unlike Python with `-O`. |
| `from numpy import array` | There is no import of Python packages. `from rust.` takes a Rust crate, `from std.` the standard library. |
| `import shop` | Say which names you take: `from .shop import price`. |
| `d["tea"]` without that key, `xs[9]` | The program stops and names the line. `except` does not catch it. Use `d.get("tea")`. |
| `print` in the middle of a wrong program | Nothing runs until the whole program is right. |

## Words that Python does not have

| Word | Meaning |
|---|---|
| [`mutable`](../language/sharing.md#what-a-function-changes) | The caller sees the changes. |
| [`fallback`](../language/errors.md#a-value-on-failure) | `int(text) fallback 5` uses `5` only on failure, like `except Exception`. A successful `0` stays `0`. |
| [`or raise`, `or stop`](../language/errors.md) | Pass an error on or stop. A successful `None` is still a result. |
| [`raise` in the first line](../language/errors.md) | The errors that a caller may get. |
| [`enum`](../language/matching.md#enums) | A value that is one of several kinds, each with its own data. |
| [`view`, `own`](../language/sharing.md#sharing-and-copies) | Lend something, or give it away. Only for speed, or for Rust. |
| [`trait`, `implement`, `any`](../language/abstractions.md#traits) | What different types can do in the same way. |
| [`export`](../python/README.md) | What Python may use. |

What is missing altogether stands under [limits](limits.md).
