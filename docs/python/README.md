# For Python

Use Carnelian for one module and keep the rest of your application in Python. Start with a local import;
[build a wheel](wheels.md) when others need to install it.

| Page | What is there |
|---|---|
| [Compile a Python calculation](compile.md) | `@carnelian.compile` on a Python function, without a `.crn` file |
| [Numeric arrays](arrays.md) | NumPy and other buffers, without a copy |
| [Standard values and unions](values.md) | dates, decimals, UUIDs, JSON |
| [What an object owns](objects.md) | `own` in a class that Python has |
| [Keep an object, or send it to a process](pickle.md) | `pickle` and `multiprocessing` |
| [Other threads](threads.md) | which thread may use what, and the lock of Python |
| [Build a wheel](wheels.md) | a package that others can install |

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

A subclass cannot go to Python. `export` refuses it, and a function that returns a `Dog` as an `Animal` raises
`TypeError: cannot export Dog as Animal`. An object that Python has may still hold a `Dog` in a field, as long as Python does
not read that field.

Files that import one another's types use the same Python class. An `export` line controls the Python API;
[Rust](../rust/README.md) can still use all public names.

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

## Errors

An exported error becomes a Python exception with the same fields, and `str(error)` gives what its `__str__` says.
The original error is its `__cause__`.
That has its own class, too, if Python has it: export it from the file that defines it.

A function may say `raise` alone, or `raise ValueError`. Python then gets the exception of the error that it was: your own, if
that is exported, and otherwise that of its family, such as `ValueError`, with the same text.

Python can make one, too, from its fields in order or by name: `Coded(3, text="a")`. It has the same fields and text as one that
Carnelian raised. The text is found when it is made, so changing a field later does not change `str(error)`.

After `class BadCount(ValueError):`, Python catches it with `except ValueError`, too. This also works for `TypeError`,
`IndexError` and `RuntimeError`, and for errors below yours.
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
