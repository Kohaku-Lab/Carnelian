# The language

What the compiler understands today. `grammar.md` holds the whole grammar.

```python
class User:
    name: str
    score: float
    active: bool = True


def top_names(users: list[User], limit: int = 10) -> list[str]:
    active = [u for u in users if u.active]
    active.sort(key=lambda u: u.score, reverse=True)
    return [u.name for u in active[:limit]]
```

## Functions

- Each parameter has a type. Without `->` a function gives nothing back.
- A parameter may have a default, which is written out: a number, a text, `True`, `False` or a list
  of these. A call can say what an argument is for: `top_names(users, limit=3)`.
- A name that begins with `_` stays inside its file; every other function, class and field is public
  in Rust. Rust has no defaults, so a caller there gives every value.

## Classes

A class holds fields. `User("ann", 1.5)` makes one, with the defaults where a value is missing. In
Rust it is a `struct` with a function `new`.

## Types

| Type | Values | In Rust |
|---|---|---|
| `int` | -9223372036854775808 to 9223372036854775807 | `i64` |
| `float` | as in Python; an `int` may stand where a `float` is wanted | `f64` |
| `bool` | `True`, `False` | `bool` |
| `str` | text in `"` or `'` | `String`, `&str` as a parameter |
| `list[T]` | `[a, b]` | `Vec<T>`, `&[T]` as a parameter |

A result of `+`, `-` or `*` that does not fit into `int` stops the program and names the line.
`int(1.9)` leaves out what is behind the point, and `float(n)` makes a float.

## What is true

- `==`, `!=`, `<`, `<=`, `>`, `>=` compare values of one type, and an int with a float as they are,
  without rounding. `0 <= a < 3` works as in Python. `is` does not exist.
- `x in xs` looks into a list, `"a" in text` into a text; `not in` turns it around.
- `0`, `0.0`, `""` and `[]` count as False. An object is always true, so asking is an error.
- `and`, `or` and `not` work as in Python. `a or b` gives one of both, so both have the same type.
- `a if condition else b` chooses.

## Names

`x = 1` gives a name a value, and `x: float = 1` says the type too. A name keeps the type it has
first. An empty list needs one: `xs: list[int] = []`.

## Lists

- `[u.name for u in users if u.active]` makes a list from another.
- `xs[0]` and `xs[-1]` give an item, or stop the program when there is none. `xs[1:]`, `xs[:-1]` and
  `xs[a:b]` give a new list and never stop.
- `len(xs)` counts the items; `len(text)` counts characters.
- `xs.sort()` puts a list in order, `key=lambda u: u.score` says what to compare, and `reverse=True`
  turns the order around. Items that are equal stay as they were. A `float` that is NaN has no order
  and stops the program.

## Two names for one list

`b = a` gives a list a second name, as in Python: after `b.sort()` both are sorted. The same holds for
a field, `items = bag.items`. A number or a text cannot change, so there is nothing to notice.

A list that is in two *places* is something else. In Python, `Bag(mine)` holds the same list as `mine`;
in Rust each place has its own. Nobody can tell until one of them changes, and then it is a compile
error. So is a change to a list that belongs to the caller. The way out is a list of your own:

```python
own = [one for one in numbers]
own.sort()
```

## Errors

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raises ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise
```

A function says in its first line which errors it `raises`. Whoever calls it says what happens then,
or the program is not compiled:

| | |
|---|---|
| `load(path) or raise` | the error goes on to the caller |
| `load(path) or raise ConfigError("...")` | this error goes to the caller, and the first is its cause |
| `load(path) or stop` | the program ends and names the line, the error and its causes |

- One of these is for every call before it: `int(a) + int(b) or raise`.
- Where nothing can fail, it is for a value that counts as False: `name or raise NotFound()`.
- `raise ConfigError("...")` on a line of its own raises one.
- `class E(Exception):` is an error. Without fields it holds a message; with fields it holds those.
- `int(text)` and `float(text)` raise `ParseError`. `read_text(path)` and `write_text(path, text)`
  raise `IoError`.

In Rust such a function gives a `Result`. One error stands for itself, `IoError` is `std::io::Error`,
and several become an `enum` named after the function, here `LoadPortError`.

What a program does wrong is no error to handle: a number that does not fit or a place that is not in
the list stops the program.
