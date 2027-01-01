# For Python

Use Carnelian for one module and keep the rest of your application in Python. Start with a local import;
[build a wheel](#build-a-wheel) when others need to install it.

## Import a file

Save this as `shop.crn`. Put `export` after the imports, before the definitions. Export the types in the public
signatures as well as the functions.

```python
export Item, restock to python


class Item:
    name: str
    count: int = 0
    tags: list[str] = []


def restock(mutable item: Item, count: int = 1):
    item.count += count
```

In a Python script beside `shop.crn`:

```py
import carnelian

carnelian.allow_imports()
import shop

tea = shop.Item("tea")
shop.restock(tea, count=3)
print(tea.count)  # 3
```

`allow_imports()` lets Python find `.crn` modules alongside `.py` files. The first import uses Cargo to compile
the module and its dependencies. After edits, restart Python to load the new version. A compilation error becomes
an `ImportError` with the diagnostic from `carnelian check`.

Python gets a class, but no subclass of it: `export` refuses one, and a function that would give Python a `Dog` as an
`Animal` raises `TypeError: cannot export Dog as Animal`. Inside Carnelian such an object can stand in what Python has.

Files that import one another's types use the same Python class. An `export` line controls the Python API;
[Rust](rust.md) can still use all public names.

## Values and changes

`mutable` makes changes visible to the caller, as with `tea.count` above. It also works for lists and dicts.
Two arguments can refer to the same list. Changes through one are visible through the other.
A `view` cannot overlap a mutable argument: Python raises `ValueError` before the call for a list, dict or set, and
`RuntimeError` for an object.

Python holds a handle to the Rust object. If `ann` is the team lead, changing `team.lead.hp` also changes
`ann.hp`. Python may get another wrapper, so use `==`, not `is`. Use `copy.deepcopy` for a separate object.

A list or dict read from a field is a read-only copy. The objects inside it still share their data.
To update a list field, assign the result back to the field:

```py
tea.tags = [*tea.tags, "green"]
print(tea.tags)  # ['green']
```

`tea.tags.append("green")` would edit a copy, so it raises `TypeError`. Likewise, changing a list after passing
it to a constructor does not change the object. A result marked `view` in Carnelian is an ordinary value in Python.

Reading or changing a field from Python takes longer than with a class of Python, and more so when the object has to be
fetched first, as in `team.lead.hp`. Keep a loop over many objects in Carnelian, and call it from Python.

## Numeric arrays

A function that reads a list of numbers can also read a NumPy array, an `array.array` or a
`memoryview` without copying its elements. To change the array in place, use a mutable view:

```crn
export total, scale to python


def total(xs: list[float]) -> float:
    return sum(xs)


def scale(mutable xs: view list[float], factor: float):
    for i in range(len(xs)):
        xs[i] *= factor
```

```py
from array import array

xs = array('d', [1.0, 2.0])
scale(xs, 2.0)
print(total(xs))  # 6.0
```

Use Python 3.11 or later. The array must be one-dimensional, C-contiguous, aligned and in native
byte order. Match the element type exactly: `float` takes float64, `int` takes signed int64,
and `f32` takes float32. Use `np.ascontiguousarray(xs)` for a strided array and `xs.astype(...)`
for another dtype. The call does not silently convert an incompatible array.

**Until the call returns, other threads must not change the array. If the function changes it,
other threads must not even read it.** This includes every view and mapping of the same memory.
The GIL cannot prevent this: NumPy can release it during a calculation. If you cannot exclude
other accesses during the call, make a separate copy with `xs.copy()` before passing it in.
This restriction is for arrays, not Python lists.

Two reads may overlap. If one argument changes an array, it needs writable storage and its byte
range must not overlap another array argument (`ValueError`). Changes made before an error remain.
A function that may resize a view, or that cannot rule out calling Python while borrowing it,
rejects an array **before** running its body (`TypeError`). Pass a list instead. A plain
`mutable xs: list[float]` requires a list too. Lists can still grow and changes are written back.

The array path keeps the GIL. Omit `release_gil=True` on a function that can borrow an array.
An `own` parameter or a list that the function keeps after returning needs independent storage;
`carnelian explain` reports the copy. A returned list is a Python list, not an array. Use `bytes`
instead of `list[u8]` as a return type.

This array entry is for top-level numeric list arguments of exported functions. An explicit
argument is checked even if the parameter has a default. Methods take lists instead. The generated
`.pyi` shows the ordinary `Sequence` or `list` form: those annotations cannot express the buffer's
format, layout or write permissions.

## Standard values and unions

Pass a `datetime.date` for `Date`, a `datetime.datetime` for `DateTime`, and a
`datetime.timedelta` for `TimeDelta`. Use the exact Python classes. A timestamp is never silently
truncated to a date. A naive timestamp stays naive. An aware timestamp keeps its local time,
microseconds and UTC offset at that instant, not a time zone's changing rules or `fold`. The offset
must be a whole number of minutes. Durations keep their full range, including negative microseconds.

`Decimal` accepts a finite `decimal.Decimal`, not an integer, float or string. It keeps the sign
and representable trailing zeros. `Uuid` takes and returns `uuid.UUID`. Subclasses of these Python
classes are not accepted.

`Json` takes and returns `None`, `bool`, a signed 64-bit integer, a finite `float`, `str`, a list
of JSON values or a dict from strings to JSON values. Use these exact built-in types, not subclasses.
Each conversion makes a separate copy. Within one JSON value, repeated references to the same list
or dict share one copy, even at different depths. Every path is limited to 64 containers.
Cycles and non-string keys are errors. In `Json | None`, Python `None` means an
absent value on input. On output, both absence and `Json.Null` are `None`.

An `int | str` argument accepts a Python integer or string. The Python type selects the member
before conversion: `True`, `1` and `1.0` remain distinct in `bool | int | float`. An out-of-range
integer raises `OverflowError` rather than becoming a float. When two members can represent the
same Python value, as in `int | bigint` or `Json | str`, export separate functions instead.
Do not combine numeric alternatives in a dict key or set item: Python treats `1` and `True` as the same key.

## What an object owns

A field marked [`own`](README.md#to-hand-over) is used where it is, so every change is a change of the object. Here `Team` has
`lead: own Player` and `players: own list[own Player]`:

```py
team.players[0].hp = 5
team.players.append(Player("Eve"))
team.players.sort(key=lambda player: player.hp)
```

Such a list or dict has the methods of a `list` or `dict` of Python. It is a `MutableSequence` or `MutableMapping`, and
`list(team.players)` makes a real list, for `json.dumps` for example. A slice cannot be assigned. A set is still a copy.

**An object put there goes on as that place.** After `team.lead = ann`, changing `ann.hp` changes `team.lead.hp`. An object
has one such place: when it is in another one already, or something else holds it, Python raises `TypeError`, nothing has
changed, and `copy.copy(ann)` gives one that can go there.

**An `own` parameter takes the object away.** After `retire(ann)`, using `ann` raises `RuntimeError`. Call
`retire(copy.copy(ann))` to keep it.

**A name for a place ends when something moves there.** After `eve = team.players[2]`, removing the first player moves all behind
it. Using `eve` then raises `RuntimeError` with the line that moved it, while a plain Python list would go on. Look it up
again, as `team.players[1]`. Replacing, sorting and clearing end the names of what they move; appending and changing end none.

A function that may keep an object, such as `-> list[Player]` of its argument, needs one that stands alone. For a `list[own
Player]`, a function that only looks takes a list of Python as well, and until it returns nobody can change those objects.
A `mutable players: view list[own Player]` takes only the list of an object. A function that only looks at or changes a dict of
such objects takes only the dict of an object. Give a list, tuple or iterator of such objects, not another kind of
collection.

| In Carnelian | In Python |
|---|---|
| `int`, `u8`, other integer widths | `int`, checked against the declared range |
| `bigint` | `int` of any size |
| `float`, `f32` | `float` |
| `bool`, `str`, `bytes` | `bool`, `str`, `bytes` |
| `list`, `dict`, `tuple`, `set`, `None` | the corresponding Python values |
| `type Code = distinct str` | an ordinary string; no separate export needed |
| class | a class with defaults, keyword arguments, `==`, `repr` and `copy.copy` |
| enum | a class with a subclass for each variant |

An exported `__init__` controls construction. Methods like `__add__`, `__len__` and `__enter__` keep their Python
names. An enum variant with fields is constructed, as in `Delivery.Ship("Main St")`; a variant without fields is a
value, as in `Delivery.Pickup`. Python's `case Delivery.Ship(address):` unpacks it.

## Keep an object, or send it to a process

Values of an enum can stand inside of each other, as in a tree. Python can have 1,000 of them that way, and gets a `RecursionError`
from the 1,001st on. The `repr` of a chain of objects ends there, too, and somewhat
earlier in Python 3.11. [Very deep values](../start/limits.md#very-deep-values)
says more.

`pickle` keeps exported objects and enums, so they can go to the workers of `multiprocessing` or of a data loader:

```py
with ProcessPoolExecutor() as pool:
    print(list(pool.map(shop.count_all, [tea, milk])))
```

Every field comes back as it was, private ones too, and `__init__` does not run again. Two fields that lead to one object
or list still do; a `Json` comes back as one of its own. Where a process starts anew, as on Windows, call
`allow_imports()` at the top of the main script.

| What | Python raises |
|---|---|
| a field whose class is not exported | `TypeError` with the name of the field |
| an object right inside of another one, such as `team.players[0]` | `TypeError`. Send `team`, or `copy.copy(...)` of the player |
| an object that leads back to itself | `ValueError` |
| a file from a version of the class with other fields | `TypeError` with both lists of fields |

As always with `pickle`, load only what you trust.

## Errors

An exported error becomes a Python exception with the same fields. The original error is its `__cause__`.
For standard library errors, write `raise` on the function and leave the error out of `export`.
Python catches bad input (`ParseError`, `CsvError`, `JsonError` and other format errors) as `ValueError`.
File, network and process errors become `OSError`; a process timeout becomes `TimeoutError`.
The message and public fields stay with the exception, such as `error.line` and `error.column` for CSV.
A stop such as a failed assertion becomes `RuntimeError`.

```py
try:
    shop.restock(tea, count=1 << 62)
    shop.restock(tea, count=1 << 62)
except RuntimeError as error:
    print(error)
```

## Build a wheel

Start a package with `carnelian new shop --python`. In the new directory, with an active virtual environment:

```sh
maturin develop
maturin build --release
```

The first command installs a development build. The second makes a wheel for distribution.
`carnelian stubs users.crn -o _rs.pyi` writes the declarations for editors and type checkers.

For an [existing Cargo project](rust.md#in-a-cargo-project), enable the `python` feature in `[tool.maturin]`.
`carnelian build` generates a `python` submodule for each module with exports. In a PyO3 `#[pymodule]` function,
call `users::python::add_to(module)` to register the exports of `users.crn`. See the
[complete package](../../tests/projects/rust_python/).

## Other threads

On Python builds with a global interpreter lock (GIL), a long-running function taking plain values can release
the lock while it runs. Loops, comprehensions, sorts, file access and calls into crates count as long-running.
Methods keep the lock. You can also ask a function to keep it:

```python
export Index to python
export total to python(release_gil=False)


class Index:
    words: list[str]

    def count(self, word: str) -> int:
        return self.words.count(word)


def total(numbers: list[int]) -> int:
    return sum(numbers)
```

Python threads can share exported objects. A worker can read or assign `tea.tags`, and the calling
thread sees the new value when the worker finishes.

A function can release the GIL while working with lists, dicts and sets of plain values.
It keeps the lock where it, or a function that it calls:

- uses an object, a function as a value, or a method
- has lines of `rust:`
- reads a constant with a list, a dict or a set in it, or one that is made with one
- may raise an error of the program; `ParseError` and `IoError` are fine
- calls a Carnelian function from another file

`release_gil=True` on such a function is a compile error that names the line.

[The language](README.md) · [Functions and types](abstractions.md) · [For Rust](rust.md)
