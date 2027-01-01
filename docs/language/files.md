# Files of a program, and tests

## Several files

```python
from .shapes import Circle, area as size_of
from ..text.boxes import framed
from std.math import sqrt
```

`.shapes` is `shapes.crn` beside this file. Each extra dot moves up one directory. `std.` starts at the
[standard library](../library/README.md). A name starting with `_` is private to its file. A private field with a
default is left out of the public constructor. `carnelian run` finds imported files automatically.

## Tests and assertions

```python
def test_cost():
    assert cost(2) == 300
    assert cost(2, price=0) == 0, "a free sample costs nothing"
```

`cargo test` runs `test_` functions that take no arguments and return nothing. A failed assertion shows the
expression and, for a simple comparison, the two values. Supply a message to show that instead.
`assert False` always stops the program.

---

[The language: all pages](README.md)
