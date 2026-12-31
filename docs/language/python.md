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

An `own` field with values, such as `own list[int]`, or with a list of objects, `own list[Player]`, reads the same way.
Python cannot reach yet an object that stands right in a field, a list or a dict, as in `lead: own Player` or
`list[own Player]`: leave out that `own`, or begin the name of the field with `_` and give it a default.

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
