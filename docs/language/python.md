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
A call that changes an object cannot take the same object again in another argument.

Python holds a handle to the Rust object. Values you put into fields or read back from them are copies. To update
a list field, assign the result back to the field:

```py
tea.tags = [*tea.tags, "green"]
print(tea.tags)  # ['green']
```

`tea.tags.append("green")` would edit a copy, so it raises `TypeError`. Likewise, changing a list after passing
it to a constructor does not change the object. A result marked `view` in Carnelian is an ordinary value in Python.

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

If another thread accesses an object while a method is changing it, the conflicting access raises `RuntimeError`.
It never sees a half-written object.

### With the step generator (`CARNELIAN_STEPS=1`)

An exported object belongs to the thread that made it. On that thread, changing `team.lead.hp` changes
`ann.hp` if `ann` is the lead. The same holds when `best([ann])` returns `ann`. Python may get another
wrapper, so use `==`, not `is`. Use `copy.deepcopy` for a separate object.

A list or dict read from a field is a read-only copy. To add a player, assign the whole list:
`team.players = [*team.players, ann]`. The players in the list still share their data with the original
objects. A list returned from a function can be changed independently of the list passed to it.

For a worker, pass values such as the name and score, then make the object in that worker. Using the
original object in another thread raises `RuntimeError`, even if it is inside a list or dict. Release all
references on the creating thread: if another thread discards the last Python reference, the object and
what it holds can stay in memory for the rest of the process. This can accumulate in a long-running service.

A function on plain values can still release the GIL, also where it works with lists, dicts and sets of
plain values. It keeps the lock where it, or a function that it calls:

- uses an object, a function as a value, or a method
- has lines of `rust:`
- reads a constant with a list, a dict or a set in it, or one that is made with one
- may raise an error of the program; `ParseError` and `IoError` are fine
- calls a Carnelian function from another file

`release_gil=True` on such a function is a compile error that names the line.

[The language](README.md) · [Functions and types](abstractions.md) · [For Rust](rust.md)
