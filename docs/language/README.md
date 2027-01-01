# The language

Carnelian checks types before a program runs. If you know Python, start with a [small program](#run-a-program)
or look up the words that change how you read a line.

| Carnelian's own words | How to read them |
|---|---|
| [`mutable`](sharing.md#what-a-function-changes) | The caller sees changes to this argument. |
| [`own`](sharing.md#hand-over-with-own) | The object moves to the function, or to its caller. |
| [`view`](sharing.md#lend-with-view) | Borrowed to read. The function cannot keep it. |
| [`any`](abstractions.md#traits) | Accept any type with this trait. |
| [`fallback`](errors.md#a-value-on-failure) | Use this value if the call fails. |
| [`or raise`](errors.md) | Pass an error on to the caller. |
| [`or stop`](errors.md) | Stop the program and report the error. |
| [`raise`](errors.md) | These are the errors the caller may receive. |
| [`implement`](abstractions.md#structs-and-adding-methods) | Add methods to a type, optionally to satisfy a trait. |
| [`distinct`](abstractions.md#distinct-types) | Make a new type, not another name for the same type. |
| [`export`](../python/README.md) | Make these names available to Python. |

## Run a program

Save this as `shop.crn` and run `carnelian run shop.crn`. It prints `3 teas: 450 cents`.

```python
def cost(count: int, price: int = 150) -> int:
    """Return the total in cents."""
    return count * price


def main():
    cups = 3
    print(f"{cups} teas: {cost(cups)} cents")
```

`main()` is the entry point. `carnelian check shop.crn` checks the file without running it.
For command-line arguments, `from std.env import args` gives you `args()`. Both `carnelian run shop.crn tea`
and `carnelian run shop.crn -- tea` give `["tea"]`. To pass `--` itself first, write `-- --`.

## All pages

| Page | What is there |
|---|---|
| [Functions](functions.md) | parameters, defaults, extra arguments and names |
| [Names, types and numbers](values.md) | `int`, `float`, `None`, constants, bytes and bits |
| [Texts](texts.md) | f-strings, slices, templates |
| [Conditions and loops](control-flow.md) | `if`, `for`, `while` |
| [Collections](collections.md) | lists, tuples, dicts, sets, comprehensions, sorting |
| [Classes](classes.md) | fields and methods |
| [More about classes](objects.md) | `__init__`, inheritance, special methods, `with` |
| [Enums, match and unions](matching.md) | one of several kinds, and how to tell them apart |
| [Errors](errors.md) | `raise`, `fallback`, `or raise`, `or stop`, `try`, files |
| [Giving one item at a time](iterators.md) | `yield` |
| [Waiting, and work side by side](async.md) | `async`, `await`, `together` |
| [Changes, sharing and copies](sharing.md) | `mutable`, `view`, `own`, and what is copied |
| [Functions, types and what they share](abstractions.md) | functions as values, generics, traits |
| [Files of a program, and tests](files.md) | imports between files, `assert`, `test_` |
| [Grammar](grammar.md) | the exact syntax |

From here: [For Python](../python/README.md) · [For Rust](../rust/README.md) ·
[The standard library](../library/README.md) · [Coming from Python](../start/from-python.md) · [Examples](../../examples/README.md)
