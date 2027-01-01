# The language

Carnelian checks types before a program runs. If you know Python, start with a [small program](#run-a-program)
or look up the words that change how you read a line.

| Carnelian's own words | How to read them |
|---|---|
| [`mutable`](#what-a-function-changes) | The caller sees changes to this argument. |
| [`own`](#to-hand-over) | The thing itself is handed over, to the function or to its caller. |
| [`view`](#only-lent) | Only lent, to look at. |
| [`any`](abstractions.md#traits) | Accept any type with this trait. |
| [`or raise`](#errors) | Pass an error on to the caller. |
| [`or stop`](#errors) | Stop the program and report the error. |
| [`raise`](#errors) | These are the errors the caller may receive. |
| [`implement`](abstractions.md#structs-and-adding-methods) | Add methods to a type, optionally to satisfy a trait. |
| [`distinct`](abstractions.md#distinct-types) | Make a new type, not another name for the same type. |
| [`export`](python.md) | Make these names available to Python. |

[Collections](#collections) · [Classes](#classes) · [None](#none) · [Match](#match) · [Files](#files) ·
[Sharing and copies](#sharing-and-copies) · [Differences from Python](#differences-from-python)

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

## Functions

Read `count: int` as “count is an integer” and `-> int` as “returns an integer”. Omit the arrow when the
function returns nothing. `cost(3)` uses the default price; `cost(3, price=200)` returns `600`.

The first string in a file, class or function is its documentation. `#` starts a comment.

### Waiting for a result

Call an `async def` with `await`, inside another `async def`. This applies to methods too,
including those in `implement`. Write `await fetch(url) or raise` to wait and then pass on the
error. `try` and `or stop` also handle errors after the wait. A loop that uses `await` waits for
one call to finish before it starts the next. Use `together` for independent calls.

`async def main()` starts one Tokio runtime on the current thread. `carnelian run` adds Tokio
and reports an error that escapes `main` with a nonzero exit code. In a Cargo project, run
`cargo add tokio --features rt,time,net`. The Rust entry point still calls `shop::main()`.
To reuse its work, move it to another `async def` and await that function instead of `main`.

An `async def` can also stand inside a function. A direct `await` borrows the names it reads
from outside until it returns. You can call it again. Passing its call to `tokio.spawn` instead
hands the task those names and the function itself. Neither can be used after that handoff.
See [Async calls in Rust](rust.md#async-calls) for the difference between starting and waiting.

An async function cannot call itself, even indirectly. It cannot be stored as a callback,
be decorated or be exported to Python.

### Independent calls

A `together:` block starts one call per line. Give the results new names and use them after the
block. Calls may also stand alone, or give a tuple to several new names.

```python
def subtotal(xs: view list[int]) -> int:
    return sum(xs)


def compare(left: list[int], right: list[int]) -> int:
    together:
        a = subtotal(left)
        b = subtotal(right)
    return a - b
```

The caller prepares the calls in order, including their receivers, arguments and defaults.
If preparation fails, none starts. Otherwise each line runs on a separate thread; the last
runs on the caller's thread. All finish before the first error in source order is reported.
Changes already made are not undone.

A shared list cannot cross threads. `view list[int]` lets `subtotal` read the numbers without
sending the list's handle or copying it. The caller keeps the guard until both calls finish.
`view` and `own` describe one layer: items must also be safe to send. A line cannot change
or take what another uses, even through a different name.

For network or file waits, put `await` on **every** call instead. All waits share one task.
If one fails, the others are cancelled. Entered `with` blocks and `finally` clauses finish
from the inside out before an outer `except` gets the error. Do not block the task to wait
for another line. This example reads two files. In a Cargo project, enable Tokio's `fs` feature.

```python
from rust.tokio.fs import read_to_string


async def read_pair(left: str, right: str) -> tuple[str, str] raise IoError:
    together:
        a = await read_to_string(left) or raise
        b = await read_to_string(right) or raise
    return a, b
```

Use `[size(path) together for path in paths]` for a list, or
`[await fetch(url) together for url in urls]` for independent waits. The source and filters
run first, in order. Each accepted item gets a job, with arguments evaluated when the job
starts. After an error no new job starts. Results follow input order, not completion order.
Synchronous comprehensions use at most the available parallelism. **Items must not wait for
one another**: use a block when threads need to coordinate.

### Extra arguments and names

```python
def total(base: int, *items: int, scale: int = 1, **options: int) -> int:
    return (base + sum(items) + options.get("extra", 0)) * scale
```

`total(1, 2, 3, scale=2, extra=4)` returns `20`. Inside the function, `items` is the list `[2, 3]` and
`options` is the dict `{"extra": 4}`. Both are read-only.

Parameters after `*items` need names at the call site. A bare `*` does the same without collecting items:
`def show(text: str, *, width: int):` takes `show("tea", width=8)`.

At the call site, `total(1, *numbers, **extras)` unpacks the items and entries. Use a literal list, tuple or
dict with known keys to fill fixed parameters. A variable number of arguments goes to `*items` or `**options`.

## Names and types

A name keeps its type. `cups = 3` infers `int`; `price: float = 3` converts the integer to `3.0`.
Inside a function, the first use that tells what `[]`, `{}` or `set()` holds gives it its type.

```python
orders = []
orders.append("tea")  # orders is a list[str]
```

A dictionary can get its key and value types from different lines. `None` beside an `int` makes
`int | None`, in a list, a set or either part of a dictionary. `[None, 3]` and `[3, None]` both
give `list[int | None]`. `slots = [None] * n` gets the same type from `slots[0] = 3` later.
If nothing fills in the type, write it yourself: `slots: list[int | None] = [None] * n`.

Where `T` fits `U`, `T | None` fits `U | None`. For example, an `int | None` can go in a
`float | None` field. Only a present value is converted. A whole `list[int | None]` cannot stand
for a writable `list[float | None]`: the second list could receive a fraction.

Each tuple position has its own type. `(1, None)` gives `tuple[int, None]` and also fits
`pair: tuple[int, str | None] = (1, None)`.

`text.upper()` returns new text. Write `text = text.upper()` to keep it. A line like `sorted(xs)` that
makes a value and does nothing with it is an error. Use `xs.sort()` to change the list or `_ = sorted(xs)`
to discard the result on purpose.

| Type | Example |
|---|---|
| `int`, `bigint`, `float`, `bool` | `42`, `bigint(2) ** 200`, `3.5`, `True` |
| `str`, `bytes` | `"tea"`, `b"tea"` |
| `list[int]`, `tuple[str, int]` | `[2, 3]`, `("tea", 2)` |
| `dict[str, int]`, `set[str]` | `{"tea": 2}`, `{"tea", "milk"}` |
| `int \| None` | a number, or no value |
| `int \| str` | either a number or text |

### Names of the whole file

```python
MINUTES = 60
SECONDS_PER_HOUR = MINUTES * 60
VOWELS = {"a", "e", "i", "o", "u"}

type Row = list[float]
```

Values at file scope are constants. Unlike Python, Carnelian evaluates `WORDS = Regex(r"\w+")` the
first time `WORDS` is used, not when the file is imported. Every use shares that same value. To change
a copy, write `letters = clone(VOWELS)`. A constant cannot depend on itself, even through a function.
Use `or stop` for a call that can fail.

`type Row` gives `list[float]` a shorter name. To keep two kinds of numbers separate, use
[a distinct type](abstractions.md#distinct-types).

## Numbers

`int` is a signed 64-bit integer. You can write `1_000`, `0xff`, `0o17` or `0b101`.

| Expression | Result |
|---|---|
| `7 / 2` | `3.5` |
| `-7 // 2`, `-7 % 2` | `-4`, `1` |
| `divmod(7, 2)` | `(3, 1)` |
| `2 ** 3`, `pow(2, 3)` | `8` |
| `int(1.9)`, `round(1.9)`, `float(2)` | `1`, `2`, `2.0` |

For integers of any size, start with a `bigint`: `n = bigint(2) ** 200`. `bigint(2 ** 200)` is too late:
`2 ** 200` overflows before the conversion. A large literal can also have a type: `n: bigint = 12345678901234567890`.
`bigint(text) or raise` reads a decimal integer or raises `ParseError`.

An `int` can stand where a `bigint` is expected. `n + 1` stays a `bigint`; `n + 0.5` and `n / 2` give floats.
Comparisons with floats do not round the integer first. Use `int(n)` to go back to 64 bits, including for an index,
shift count or integer exponent. A result that does not fit, a negative integer exponent or division by zero stops the program.

## Texts

```python
def receipt(name: str, price: float) -> str:
    return f"{name:<12} {price:,.2f}"
```

`receipt("tea", 1250.0)` left-aligns the name in 12 characters and writes the price as `1,250.00`.
Use `>` to align right, `^` to center, `f"{n:05}"` for leading zeros and `f"{part:.1%}"` for a percentage.
`repr(name)` and `f"{name!r}"` include quotes and escapes: `repr("tea")` gives `"'tea'"`.
Of an error it gives the name and what it holds, as in `PathError(path='a')`, also where `str` gives a text of its own.
`f"{name=}"` adds the name as well.

- Use either quote, triple quotes for multiple lines and raw strings such as `r"C:\tea"` for literal backslashes.
- Adjacent literals join: `"tea " "shop"` gives `"tea shop"`. You can also join f-strings or adjacent byte literals.
- `len("café")` is `4`. Indexes and slices count characters: `"café"[-1]` is `"é"`. `ord("é")` is `233` and
  `chr(233)` returns `"é"`.
- `"-" * 3` repeats text. `", ".join(names)` joins a list of strings. `line.strip().split()` removes surrounding
  whitespace and splits the line into words.

| Task | Methods |
|---|---|
| Split or replace | `split`, `splitlines`, `chars`, `replace`, `strip`, `removeprefix`, `removesuffix` |
| Search | `startswith`, `endswith`, `find`, `index`, `count` |
| Change case or width | `lower`, `upper`, `title`, `capitalize`, `zfill`, `ljust`, `rjust`, `center` |
| Test characters | `isdigit`, `isalpha`, `isspace` |

`print(*names, sep=", ", end="!")` prints a comma-separated list ending in `!` instead of a newline.
`name = input("Name: ") or stop` reads one line without its ending. End of input raises `IoError`.

### Templates

`f"<p>{name}</p>"` makes a `str`. `t"<p>{name}</p>"` keeps the two pieces of text separate from `name`.
The [HTML example](../../examples/language/templates/templates.crn) escapes the value without escaping the tags:

```python
def html(page: Template[str | int]) -> str:
    parts: list[str] = []
    for text, value in zip(page.strings, page.values):
        parts.append(text)
        parts.append(str(value).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;"))
    parts.append(page.strings[-1])
    return "".join(parts)
```

For `name = "Tea & <milk>"`, `html(t"<p>{name}</p>")` gives `"<p>Tea &amp; &lt;milk&gt;</p>"`.
This example escapes text between tags, not URLs or attributes.

- `strings` and `values` are read-only. There is one more string than values: `zip` leaves the final string,
  here `"</p>"`, for the last `append`. Adjacent values have `""` between them.
- Each expression runs once, from left to right. The receiver gets the values, not their formatted text.
  Use an f-string instead for `!r`, `:spec` or `=`.
- `Template[V]` accepts a `V` at each position. Without an annotation, mixed values infer a union:
  `t"{name}: {2}"` has type `Template[str | int]`. With no values, supply the type: `title: Template[str] = t"Menu"`.
- If every value is `None`, write the type too: `page: Template[int | None] = t"{None}"`.
- Use `t"""..."""` across lines. Write `{{` and `}}` for literal braces.

You can pass a saved template to a function if every possible value fits the type it accepts.
For example, `Template[int | str]` fits `Template[any Named | None]` if `int` and `str` implement
`Named`. A conversion makes a new template, keeps the same objects in it and leaves the original
usable. A function may borrow the new template for the call. To borrow from it afterwards, name the
converted template first. A writable list of templates still requires the same element type.

The sequences borrow the template. Use `s = page.values` locally, or pass it to a `view list[V]`
parameter. Keep the same template until the last use of `s`. To return a list, keep it across `await`,
choose between two templates or change the list, use `list(page.values)`. This copies the outer list
only. `page.values[0].hp += 1` changes the original player. `t"{clone(player)}"` keeps a separate one.

Rust sees `carnelian_std::Template<V>` with `strings()` and `values()` returning slices. A function
exported to Python can use templates inside, but cannot take or return one.

## Conditions and loops

```python
def first_discount(prices: list[int]) -> int:
    for price in prices:
        if 0 < price < 100:
            return price
    return 0
```

`if`, `elif`, `else`, `while`, `break`, `continue` and `pass` work as in Python. A variable first assigned in
an `if` must have a value on every path that reaches its next use. `price if available else 0` selects one value.

Zero, empty collections, empty text and `None` are false. `bool(x)` asks the same question as `if x:`.
`and` and `or` stop as soon as the result is known and return one of their operands. `not` returns a bool.

`if (n := len(prices)) > 3:` computes the length once. Both branches and the code below can use `n`.
A name introduced by `elif` gets its value when that test runs. In `if`, `elif` and `while`, `:=` must be
the first value tested, not an operand that `and` or `or` can skip.

`while (line := next_line()) is not None:` reads once per test, including after `continue`.
Inside that loop `line` is not `None` unless reassigned. After the loop it has its full declared or
inferred type: the final test may have assigned `None`, or `break` may have kept an earlier value.

A `for` loop can walk a collection, text, bytes or an object with `__iter__`. Use `range(3)` for `0, 1, 2`,
`reversed(items)` to start at the end and `enumerate(items, start=1)` to number items. Combine them:
`for i, (name, price) in enumerate(zip(names, prices)):`. To change the length of a list as you go, loop over
its original items with `for item in items[:]:`. A dict or a set that gets or loses entries in its own loop stops
the program at the next step, also where Python skips entries without a word. Go through `list(prices)` to do that.

### Giving one item at a time

A [playlist](../../examples/language/iterators/iterators.crn) can give the first song without
reading the rest. Write `-> yield str` for the type of **one** item:

```python
def songs(lines: list[str]) -> yield str:
    for line in lines:
        title = line.strip()
        if title and not title.startswith("#"):
            yield title
```

`queue = songs(lines)` evaluates the arguments and defaults now. The first `next(queue)` starts
the body. Each `yield` gives one item and pauses. The next request resumes just after that line.
A bare `return` or the end of the function finishes the iterator. `yield None` gives an item.

- `next(queue, default)` evaluates `default` before asking, but returns it only at the end.
  Without a default, asking past the end stops the program. Use `for` if `None` is also an item.
- `other = queue` shares the same position. `list(other)` collects the remaining songs. To start
  over, call `songs` again. You cannot `clone` an iterator.
- `title in queue` searches from the current position and stops at the first match. It consumes
  that song too. `title not in queue` consumes the same songs and reverses the answer.
- `break` leaves the remaining items for another request if somebody still holds the iterator.
  `queue.close()` ends it for everyone. `with queue as it:` closes it when the block ends, even
  on `return` or error. Closing before the first request never enters the body.
- Closing a paused iterator runs its `finally` and `with` cleanups, not the rest of its ordinary
  lines. Do not yield in a cleanup. Calling `next` on a running iterator stops the program.

For example, this function can fail while reading, not when you call it:

```python
def lines(path: str) -> yield str raise IoError:
    with (open(path) or raise) as file:
        for line in file or raise:
            yield line
```

Handle the error where you ask: `for line in lines(path) or raise:`, `next(g, None) or raise`,
`list(g) or raise` or `g.close() or raise`. You can also use `or stop` or surround the request
with `try`. An error that leaves the producer ends it and is delivered only once. Releasing the
last handle during a walk or `next` can also raise a cleanup error there. If the last handle
simply goes out of scope or is replaced, a cleanup error goes to standard error instead.

The factory type is `(str) -> yield str raise IoError`. A function returning an existing iterator
writes `-> (Iterator[str] raise IoError)`. Without parentheses, `-> Iterator[str] raise IoError`
means the **call** can fail, but reading cannot. `-> yield own T` hands over each item itself,
giving an `Iterator[own T]`. A producer takes no `view` arguments, yields no views and cannot
`await`. To return the items to Python, collect them in a list.

From Rust, `for line in lines(path)` gives a `Result<String, std::io::Error>` each time;
`songs` gives plain `String` items. To handle a cleanup error after an early exit, iterate over
`&mut g` and call `g.close()?`. A Rust drop can only report that error to standard error.

## Collections

### Lists and tuples

```python
def ends(values: list[int]) -> tuple[int, int]:
    first, *middle, last = values
    return first, last
```

`low, high = ends([2, 5, 9])` unpacks the returned tuple. Inside `ends`, `middle` is `[5]`.
The right side is evaluated before assignment, so `xs[i], xs[j] = xs[j], xs[i]` swaps two items.
`key, value = line.split("=")` takes exactly two items. The same rule applies to `for key, value in rows:`.
A starred name collects the remaining items in a new list. A wrong item count stops the program before assignment.

A tuple holds up to eight values, each with its own type. `pair[0]` selects a fixed position. A tuple is immutable.
When the number of items is known only at run time, keep them in a list.

Lists and tuples compare from left to right. The first difference decides: `[1, 9] < [2, 0]`.
If one list is a prefix of the other, the shorter comes first: `[1] < [1, 9]`.

| List operation | Effect |
|---|---|
| `xs[0]`, `xs[-1]` | first or last item; a missing item stops the program |
| `xs[1:3]`, `xs[:-1]`, `xs[::2]` | a new list; slice bounds are clipped and the step must be nonzero |
| `xs[1:3] = ys`, `del xs[1:3]` | replace or delete a slice |
| `[0, *xs, 10]`, `xs + ys`, `xs * 2` | build a new list |
| `xs.copy()`, `xs[:]` | copy the outer list |
| `xs += ys`, `append`, `extend`, `insert`, `pop`, `remove`, `clear`, `reverse` | change the list |
| `len(xs)`, `xs.index(x)`, `xs.count(x)` | length, first position or number of occurrences |

### Dicts

```python
def positions(words: list[str]) -> dict[str, list[int]]:
    found: dict[str, list[int]] = {}
    for i, word in enumerate(words):
        found.setdefault(word, []).append(i)
    return found
```

`positions(["tea", "milk", "tea"])` gives `{"tea": [0, 2], "milk": [1]}`. Keys keep their insertion order.

- `key in d` tests for a key. `d[key]` stops if it is absent. `d.get(key)` returns `None` instead;
  `d.get(key, 0)` supplies a default. `setdefault` also stores the default when the key is missing.
  After `row = d.setdefault(key, [])`, `row.append(1)` changes the list in `d`.
- `d[key] = value`, `d[key] += 1`, `d.update(other)` and `d |= other` change entries.
  `d.popitem()`, `del d[key]` and `d.clear()` remove entries.
- `d.pop(key)` removes and returns the value, stopping if the key is missing. `d.pop(key, default)`
  evaluates the default before removal, even when the key exists. With `d.pop(key, None)` the result
  is `V | None` for a `dict[K, V]`. If a stored value is `None`, its key is still removed.
- `dict(pairs)` takes anything that gives a key and a value at each step, such as `d.items()`, `enumerate(names)`
  or `zip(names, counts)`. `dict((n, n * n) for n in xs)` maps numbers to their squares.
  The last value for a key wins without moving it.
- `dict(d)` and `d.copy()` copy the outer dict. `{**d, "tea": 3}` and `d | other` also make new dicts.
- Iterate over keys, `d.items()` or `d.values()`. In `for key, n in d.items():`, `d[key] = n + 1` updates
  the current entry. To remove a key and keep iterating, loop over `list(d)` instead.

### Sets

`set(["tea", "tea", "milk"])` keeps one of each item. Set items follow the same rules as dict keys.

| Expression | Method | Meaning |
|---|---|---|
| `a \| b` | `a.union(b)` | all items in either set |
| `a & b` | `a.intersection(b)` | items in both |
| `a - b` | `a.difference(b)` | items in `a` but not `b` |
| `a ^ b` | `a.symmetric_difference(b)` | items in exactly one |
| `a <= b`, `a >= b` | `issubset`, `issuperset` | inclusion; use `<` or `>` for strict inclusion |

`a.isdisjoint(b)` tests for no common items. `copy()` makes a new set. Use `add`, `discard`, `remove`, `pop`,
`update`, `intersection_update`, `difference_update`, `symmetric_difference_update` and `clear` to change a set.
`discard` ignores a missing item; `remove` stops if it is missing.

### Equality, order and keys

| Type | `==` | Sorting, `min`, `max` | Dict key or set item |
|---|---|---|---|
| `int`, `bigint`, `bool`, `str`, `bytes` | Yes | Yes | Yes |
| `float`, `f32` | Yes | Yes | No |
| Tuple | If every part can | If every part can | If every part can |
| List | If its items can | If its items can | No |
| Set | Yes | No; `<` means proper subset | No |
| Dict | If its values can | No | No |
| Class | By fields or `__eq__` | With `__lt__` | With [`__hash__`](abstractions.md#objects-as-keys) |
| Enum | By variant and contents | With `__lt__` | If all fields can be keys |
| `T \| None` | If `T` can | No | If `T` can be a key |
| `Date`, `DateTime`, `TimeDelta`, `Duration`, `Instant`, `Decimal`, `Uuid` | Yes | Yes | Yes |
| `Hash` | Algorithm and current digest | No | No |

Unlike Python, Carnelian rules out floating-point keys because NaN does not equal itself.
Sorting, `min` and `max` stop if a comparison reaches NaN. Two sets need not contain one another,
so use a key such as `key=lambda s: len(s)` to sort them.

### Comprehensions and sorting

```python
def biggest(rows: list[list[int]]) -> list[int]:
    positive = [x for row in rows for x in row if x > 0]
    return sorted(positive, reverse=True)[:3]
```

Read each `for` and `if` from left to right. Use braces for a set (`{len(w) for w in words}`) or a dict
(`{w: len(w) for w in words}`). `sum`, `min`, `max`, `any` and `all` also accept a generator expression:
`any(price < 100 for price in prices)`. `max(prices, default=0)` evaluates the default even for a nonempty list.

A generator expression is an `Iterator[T]`. Save it, pass it to a function or return it:

```python
def squares(n: int) -> Iterator[int]:
    return (i * i for i in range(n))


def show_squares():
    g = squares(4)
    h = g
    print(next(h))  # 0
    print(list(g))  # [1, 4, 9]
    print(list(h))  # []
```

The first `for` gets its source immediately. Each request runs the filters, inner loops and item expression
only until the next match. Replacing the source name does not replace the source, but appending to a list
can add items to the walk. Use `[i * i for i in range(n)]` to get all the values now.

For `g = (int(s) for s in rows)`, handle `ParseError` **when reading**: `list(g) or raise`.
The return type is `(Iterator[int] raise ParseError)`. Errors while getting the outer source belong to
construction. The same [iterator](#giving-one-item-at-a-time) rules apply to closing, sharing and borrowing.
`join`, `extend` and `update` can consume a generator directly. If a later item fails, earlier updates remain.

`sorted` returns a new list; `xs.sort()` changes `xs`. Both are stable and accept `key` and `reverse`, as in
`sorted(words, key=len)`, `sorted(words, key=str.lower)`, or `sorted(words, key=lambda word: len(word))`.
`min` and `max` also accept a key or several values.

`map(f, xs)` applies a function to each item. `filter(test, xs)` keeps matches and `filter(None, xs)` keeps
truthy items. Like `zip`, they process one item at a time. `list(...)` collects the results.

## Classes

```python
class Item:
    LIMIT = 100
    name: str
    count: int = 0

    def add(mutable self, n: int):
        self.count = min(self.count + n, self.LIMIT)

    def label(self) -> str:
        return f"{self.name}: {self.count}"
```

`tea = Item("tea")` starts with `count` set to zero. After `tea.add(3)`, `tea.label()` returns `"tea: 3"`.
`count: int = 0` declares a field. Each object gets its own defaults. `LIMIT = 100` declares a class constant.
Class constants follow the same rule as file constants: even `LIMIT = read_limit()` runs just once,
on first use. In a field default like `count: int = LIMIT`, the name refers to the class or an inherited constant.
In a method, use `self.LIMIT` or `Item.LIMIT`; a bare `LIMIT` refers to the file constant.
See [building objects](abstractions.md#building-objects) for `__init__`, `@classmethod` and `@staticmethod`.

Unlike Python, Carnelian evaluates a default each time you leave out that argument, not when the function
is defined. With `def moved(by: Point = Point(1)) -> int:`, each `moved()` gets a fresh point. The same
goes for fields: `at: Point = Point()` gives each object its own point. Explicit arguments run first,
then missing defaults in declaration order. Defaults can call functions and use constants, but not `self`
or other parameters. Handle a call that can fail with `or stop`.

## What a function changes

A function reads its arguments by default. `mutable` marks an argument it changes. The same applies to `self`.

```python
def restock(mutable items: list[Item], count: int):
    for item in items:
        item.add(count)
```

`restock(items, 2)` changes the caller's items. A method can also change a fresh object if you use the result:
`roll = Rng(42).randint(1, 6)` uses a generator from `std.random`. Give the object a name if you want to keep
the change instead.

## None

`int | None` means a number or no value. Check for `None` when zero should count as a real value.

```python
def display(count: int | None) -> str:
    if count is None:
        return "unknown"
    return str(count)
```

`display(0)` returns `"0"`. By contrast, `count or 10` uses `10` for both `None` and zero.
`isinstance(count, int)` also accepts zero.

The compiler follows `if`, early returns, `while`, `and`, `or` and comprehension filters. A check on a field like
`node.next` holds until something can change it or its owner. A field can refer to another object of the same type:

```python
class Node:
    value: int
    next: Node | None = None

    def total(self) -> int:
        result = self.value
        node = self.next
        while node is not None:
            result += node.value
            node = node.next
        return result
```

## Enums

An enum names the alternatives and the data each one carries.

```python
enum Delivery:
    Pickup
    Ship(address: str)
```

`Delivery.Pickup` is a value. `Delivery.Ship("12 Main St")` carries an address. Enums can also have methods,
constants and recursive variants. Equality compares the variant and its contents. Define `__lt__` to order enums.

An enum never changes. An object that it holds is shared as everywhere, and changes for all who have it. With `own`, as in
`Move(who: own Player)`, the player stands right in the enum: a `case` can read it, and changing it is an error. Write
`Move(who: Player)` for one that changes. Where two names for such an enum are both still used, as after `other = turn`,
the program may copy the player as well.

## Match

`match` takes the first case that fits. Cover every alternative. A guard (`if`) can fail, so give that case a fallback.

```python
def destination(delivery: Delivery) -> str:
    match delivery:
        case Delivery.Pickup:
            return "counter"
        case Delivery.Ship(address) if address == "":
            return "address needed"
        case Delivery.Ship(address):
            return address
```

| Pattern | Meaning |
|---|---|
| `0`, `True`, `None`, `"tea"`, `b"x"` | a literal value |
| `name`, `_` | bind a value or ignore it; a bare name is not a constant |
| `"north" \| "south" as direction` | either alternative, named `direction` |
| `("q", _) \| (_, 7)` | the first item is `"q"` or the second is `7` |
| `[first, *rest]` | a nonempty list |
| `(x, 0)` | a tuple; `match x, y:` checks two values together |
| `Delivery.Ship(address=place)` | bind a field by name; `Delivery.Ship()` ignores it |

Alternatives bind the same names with the same types. `case (b"a" | b"b", n):` binds `n` for either tag.
A bound name refers to the matched value. Changing a list through that name changes the original list.
A `match` can also return a value: write `return match delivery:` or `place = match delivery:` and put an
expression after each case, such as `case Delivery.Pickup: "counter"`.

## Unions

Use a union when the alternatives are already different types.

```python
type Id = int | str


def label(key: Id) -> str:
    match key:
        case int(n):
            return str(n + 1)
        case str(text):
            return text.upper()
```

`keys: list[Id] = [1, "tea"]` declares a mixed list. With `if isinstance(key, int):`, `key` is an integer in the
branch and a string in the `else`. Printing and equality use the contained value: `1` equals `1.0`, not `"1"`.

For a class in a union, `case Item(name, count):` binds the fields. `case Item():` tests the type and lets you use
the original variable as an `Item`. `case Item() as item:` also names the object. For an enum, use
`isinstance(delivery, Delivery.Ship)` to ask which variant it holds.

## Errors

A function lists the errors it can pass to its caller after `raise`.

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raise ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise
```

| At the call site | On failure |
|---|---|
| `load_port(path) or raise` | pass the error on |
| `load_port(path) or raise ConfigError("bad port")` | raise a new error with the original as its cause |
| `load_port(path) or stop` | end the program and report the line, error and causes |

One `or raise` covers all failing calls in `int(a) + int(b) or raise`. With no failing call, `or raise` and
`or stop` test truth instead: `name or raise ConfigError("missing name")` rejects an empty string.

### Handling an error

```python
def port_or_default(path: str) -> int:
    try:
        port = load_port(path)
    except ConfigError:
        return 8080
    except ParseError as error:
        print(error)
        return 8080
    else:
        return port
    finally:
        print("checked", path)
```

A matching `except` handles a call without `or raise`. `except (A, B)` handles either error. `except Exception`
handles all errors. A bare `raise` passes on the current error. `raise Other() from error` names a cause;
`from None` drops it. An error class without fields takes a message; one with fields takes their values.
`str(error)` is that message, or the class with its fields, as in `Low(level=-3)`, unless the class has a `__str__`.

An error can be a kind of another one. It has the fields of that one before its own:

```python
class AppError(Exception):
    code: int


class PathError(AppError):
    path: str


def find(path: str) -> str raise AppError:
    if path == "":
        raise PathError(4, path)
    return path


def found(path: str) -> str:
    try:
        return find(path)
    except PathError as error:
        return "no path " + error.path
    except AppError as error:
        return f"error {error.code}"
```

`raise AppError` in a head stands for that error and every kind of it, so name only the one above. The first `except`
that fits gets the error: put `PathError` before `AppError`. A call that can raise `AppError` needs an `except` for that,
or none, as there may be other kinds. In `except AppError as error`, `error` has the fields of `AppError`. A bare `raise`
there passes on the same `PathError`, with what you changed.

A `PathError` can stand wherever an `AppError` is asked for, as in `show(error)` for `def show(error: AppError)`.

An error is a value. Change one (`error.code += 1`) before a list, a field, a `lambda` or another name has it:
each has one of its own, so a change after that is an error.

`finally` runs on normal exits, returns and errors. `or stop`, a missing list item or a failed assertion stops
the program directly; `except` does not catch a stop.

### Files

`read_text(path) or raise` reads a whole UTF-8 file. `write_text(path, text)` replaces it. For raw data use
`read_bytes` and `write_bytes`. These operations can raise `IoError`.

```python
def shouted(source: str, target: str) raise IoError:
    with (open(source) or raise) as old, (open(target, "w") or raise) as new:
        for line in old or raise:
            new.write(line.upper()) or raise
```

`open` reads by default. `"w"` replaces the file and `"a"` appends. `file.read()` reads the remaining text.
A loop reads one line at a time, with line endings normalized to `\n`. Writes preserve the supplied endings.
`with` closes files in reverse order. The `or raise` on `open` also covers errors on close.

## Tests and assertions

```python
def test_cost():
    assert cost(2) == 300
    assert cost(2, price=0) == 0, "a free sample costs nothing"
```

`cargo test` runs `test_` functions that take no arguments and return nothing. A failed assertion shows the
expression and, for a simple comparison, the two values. Supply a message to show that instead.
`assert False` always stops the program.

## Several files

```python
from .shapes import Circle, area as size_of
from ..text.boxes import framed
from std.math import sqrt
```

`.shapes` is `shapes.crn` beside this file. Each extra dot moves up one directory. `std.` starts at the
[standard library](../library/README.md). A name starting with `_` is private to its file. A private field with a
default is left out of the public constructor. `carnelian run` finds imported files automatically.

## Sharing and copies

`b = a` gives a list another name. After `b.sort()`, both names show the sorted items. The same applies to fields
and items: `row = rows[0]` refers to the first row, and after `rows.append(a)` a change of `a` shows in `rows`.
An object in two lists is one object. This is as in Python, and needs no word.

Use `clone` to keep an independent copy, including nested values:

```python
def two_rows() -> list[list[str]]:
    row = ["free", "free"]
    rows = [clone(row)]
    row[1] = "taken"
    rows.append(row)
    return rows
```

The copy has everything once, as `copy.deepcopy` of Python does: an object that stands in two places of `a` is
one object in both places of `clone(a)`. A function in it is the same one in the copy, with
all that it uses. An iterator cannot be copied, nor an object that has one in a field.

Two words make a place faster. Without them a program means the same, so add them where time matters.

| Before a type | A parameter | What the caller has afterwards |
|---|---|---|
| nothing | is shared; the function may keep it | the same thing |
| [`view`](#only-lent) | is lent for the call; the function cannot keep it | the same thing |
| [`own`](#to-hand-over) | is handed over | nothing; using the name again is an error |

Numbers, texts, bytes, tuples and enums never change, so nobody can tell whether they are shared. They do not take
`view`. `own str` saves a copy of a text that the function keeps.

### Only lent

`view` before a list, dict, set or object lends it. With `mutable`, the function can change it as well:

```python
def in_stock(items: view list[Item]) -> int:
    return sum(item.count for item in items)


def fill(mutable counts: view list[int], n: int):
    for i in range(len(counts)):
        counts[i] = n
```

If a list changes through another name while a function has a `view` of it, the program stops and names the line.

### Results to look at

A result can be a `view`, too. It refers to part of an input, and the caller can read it but not change it:

```python
class Stock:
    items: list[Item]

    def first(self) -> view Item | None:
        return self.items[0] if self.items else None

    def available(self) -> list[view Item]:
        return [item for item in self.items if item.count > 0]
```

`list[view Item]` is a new list of the same items. You can also build it with `append`, `extend` and `insert`,
or sort and join such lists.

An `own` item or field cannot be such a result: return its number with `-> int`, or `clone(self.items[0])`.

### What is copied

`carnelian explain shop.crn` lists the copies that a program makes, why, and which of them are in a loop. Most are
texts: a text that a function keeps or returns is copied unless it is [handed over](#to-hand-over) as `own str`.

### To hand over

`own` before a parameter takes the thing itself, for a function that keeps it or uses it up:

```python
def remember(mutable history: list[Item], item: own Item):
    history.append(item)
```

After `remember(history, tea)`, `tea` has no value any more. If something else still has the item, such as another
list, the program stops there instead of making a copy.

`own` also stands before a result, a field, or what a list or a dict holds. `list[own Item]` keeps the items
themselves in the list, next to each other, instead of pointers to them:

```python
def restocked(names: view list[str]) -> own list[own Item]:
    items: list[own Item] = [Item(name) for name in names]
    first = items[0]
    first.count = 5
    return items
```

`first` still refers to the first item. While a name does that, the program stops if the item would move, as with
`items.pop(0)` or `items.sort()`, also in a function that got the list. An item is in one such list only: `items.copy()` is an error, and
`[clone(item) for item in items]` makes a second list. A class cannot have an `own` field of itself, which would
have no end: write `next: Node | None`, or `children: own list[own Node]`.

A function with a `view list[Item]` takes a `list[own Item]` as well if it leaves the items with the list.
It can read `items[0].count` or, with `mutable`, change it. To give the first item back, return `clone(items[0])`.
The same goes for the values of a `view dict[str, Item]`. Such a function cannot yet use the list as a whole, as
`items.sort()` or `f"{items}"` do, or change one item while another has a name; write `view list[own Item]` for that. A plain `list[Item]` is one that the function may keep,
so it does not take a `list[own Item]`.

## Speed

Compiled with `--release`, all 39 everyday benchmarks ran faster than in CPython 3.13 on Windows, and 36 of them at least
1.2 times as fast ([`daily.py`](../../tests/speed/daily.py) has most of them):

| Work | Times as fast as Python |
|---|---|
| Joining texts with `+=` in a loop | 224 |
| Float loops, recursion | 88, 40 |
| Calling methods, changing fields | 25, 14 |
| List comprehensions, `for ch in text:` | 15, 13 |
| Integer dicts, counting in a dict | 5.8, 5.5 |
| Sorting integers, sorting with a `key` | 3.8, 3.0 |
| Making objects | 2.1 |
| f-strings, `str.replace` | 1.5, 1.2 |
| Reading a file line by line | 1.2 |
| Grouping texts into lists, `&` and `-` on sets of texts | 1.1 |

The last row is slow because each `str` that goes into a list or a set is copied. Group by integers where there are
many repeated texts. `text[i]` counts characters from the start of the text, so walk a long text with
`for ch in text:`.

When all 1,000 players of a list are healed 2,000 times, `view` before the list was 1.2 times as fast as no word, and
`list[own Player]` 3.0 times. An item from `yield` took about 2 ns more than the same loop without it.

Python takes longer to get at a field of a Carnelian object than at one of its own: `team.lead.hp` took 131 ns, and 34 ns
in Python alone. So let a function in Carnelian go through many objects, and give Python the result.

## Bytes, bits and small numbers

`data = b"\x00a"` contains two bytes. `data[1]` is the integer `97`; `data[1:]` is `b"a"`.
`bytes([1, 2])` builds bytes from integers. `text.encode()` and `data.decode() or raise` convert UTF-8;
invalid input raises `ParseError`. `data.hex()` writes hexadecimal digits. `ord` accepts a single byte too.

Use `&`, `|`, `^`, `<<` and `>>` on integers: `flags & 0b100` selects one bit.
A sized number specifies storage: `u8`, `u16`, `u32`, `u64`, `usize`, `i8`, `i16`, `i32` or `f32`.
Calculations use `int` or `float`. `sizes.append(u8(n))` checks the range before storing the result.

## Next steps

- [Functions and types](abstractions.md): pass functions, customize objects and share behavior across types.
- [For Python](python.md): import a `.crn` file or build a wheel.
- [For Rust](rust.md): call crates, add a module to a Cargo project or eject to Rust.
- [Examples](../../examples/README.md) · [Grammar](grammar.md) · [Standard library](../library/README.md)

## Differences from Python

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
