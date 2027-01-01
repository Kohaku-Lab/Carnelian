# More about classes

## Building objects

Use the default constructor when callers already have the [fields](classes.md). Use `__init__` when the
caller has something else, such as a seat code.

```python
class Seat:
    row: int
    letter: str

    def __init__(self, code: str):
        parts = code.split("-")
        self.row = int(parts[0]) or stop
        self.letter = parts[1]
```

`Seat("12-B")` has row `12` and letter `"B"`. Once every field has a value, including defaults, `__init__` can
call methods, pass `self` to a function or return early. An `__init__` that declares `raise` makes construction
itself a [call that can fail](errors.md).

### Read-only properties

```python
class Rectangle:
    width: int
    height: int

    @property
    def area(self) -> int:
        return self.width * self.height
```

Read `r.area`, not `r.area()`. Every read calls the getter again. After `r.width = 5`, the next
read uses the new width. To test an optional result and use that same result, give it a name first.
A property is not storage: it has no setter, and its result cannot stand for a writable place.

A getter takes only a read-only `self` and returns a value. It can update a local total or append to
a list it creates. It cannot change `self` or any object reached through it, even under another name.
Use an ordinary method to make such changes, raise, await or yield. An out-of-range subscript or
arithmetic overflow still stops the program.
A trait can require a property, and a subclass can override one and read `super().area`. Python sees
the same read-only property, including in the generated type stub.

### Static and class methods

```python
class Ticket:
    holder: str
    price: int
    STANDARD = 500

    @staticmethod
    def valid(name: str) -> bool:
        return len(name.strip()) > 0

    @classmethod
    def standard(cls, name: str) -> Ticket:
        return cls(name.strip(), cls.STANDARD)

    def cost(self) -> int:
        return self.price

    def line(self) -> str:
        return f"{self.holder}: {self.cost()}"
```

`Ticket.valid("Ann")` needs no object. `Ticket.standard("Ann")` gets the class as `cls` and builds a ticket.
An inherited class method receives the subclass. Both decorators also work on enums and in `implement` blocks.

## Inheritance

```python
class Reduced(Ticket):
    def cost(self) -> int:
        return super().cost() // 2


def receipt(ticket: Ticket) -> str:
    return ticket.line()
```

`receipt(Reduced("Ann", 500))` returns `"Ann: 250"`. `Reduced` inherits the fields and `line` from `Ticket`.
The call to `self.cost()` in `line` selects the override. `super().cost()` calls the parent method.
Use `super().__init__(...)` to run the parent's initializer.

`Ticket` accepts a `Ticket` or a subclass, including one from another file. `any Ticket` means the same. The object
keeps its own class: its methods, `ticket.KIND`, `print`, `==`, `clone` and `to_json` come from there, while
`Ticket.KIND` is always the one of `Ticket`. A class can have one parent class and several [traits](abstractions.md#traits).

After `if isinstance(ticket, Reduced):`, `ticket` is a `Reduced` and has its fields. If you check a field
instead of a name, another part of the program could put a different object there afterwards. So the program checks the class
again at each read, and stops at that line if it is no longer a `Reduced`.

Some places take exactly one class:

- `own Ticket` has room for a `Ticket` and nothing more. Write `Ticket` instead for a pointer, which can lead to any kind of
  ticket.
- A `list[Reduced]` is no `list[Ticket]`, because a function could put a plain `Ticket` into it. Write the type where you
  make the list: `tickets: list[Ticket] = [Reduced("Ann", 500)]`. A list with both, such as
  `[Reduced("Ann", 500), Ticket("Bo", 500)]`, is a `list[Ticket]` already.
- A subclass cannot override a method with a type parameter, such as `def pick[T](self, one: T) -> T:`.

A subclass may have a field that cannot be printed or compared, such as a function. That is an error only if the program
prints or compares a `Ticket` somewhere, and the message names that line. Give the subclass a `__repr__` or an `__eq__` then.

An override may keep an argument, even if the parent's method only reads it. It may also return a part of its object where
the parent returns something new, as long as nothing changes that result through a `Ticket`. If the parent's method says
`mutable self`, an override may change the object as well.

## Special methods

The operation determines which method runs. For instance, `len(basket)` calls `basket.__len__()`.
The result must be nonnegative. A negative result stops the program at the call, including when
`if basket:` uses `__len__` because there is no `__bool__`. An explicit call to `basket.__len__()`
returns the method's own value.

```python
class Basket:
    names: list[str]

    def __len__(self) -> int:
        return len(self.names)

    def __contains__(self, name: str) -> bool:
        return name in self.names
```

`"tea" in Basket(["tea"])` is true. Here are the other operations you can define on classes and enums.

| Expression | Method |
|---|---|
| `print(x)`, `str(x)`, `f"{x}"` | `__str__`, falling back to `__repr__` |
| `f"{x!r}"`, displaying `[x]` | `__repr__` |
| `x == y`, `x != y` | `__eq__`; by default equality compares fields |
| `x < y`, `x > y`, `sorted(xs)`, `min(xs)`, `max(xs)` | `__lt__` |
| `x <= y`, `x >= y` | `__le__` |
| `x + y`, `x - y`, `x * y` | `__add__`, `__sub__`, `__mul__` |
| `x / y`, `x // y`, `x % y`, `x ** y` | `__truediv__`, `__floordiv__`, `__mod__`, `__pow__` |
| `+x`, `-x`, `~x` | `__pos__`, `__neg__`, `__invert__` |
| `abs(x)`, `int(x)`, `float(x)` | `__abs__`, `__int__`, `__float__` |
| `len(x)`, `if x:` | `__len__`; `__bool__` takes precedence for truth tests |
| `item in x`, `x[i]`, `x[i] = item` | `__contains__`, `__getitem__`, `__setitem__` |
| `for item in x:` | `__iter__`, returning a list |
| `x(arg)` | `__call__` |
| `hash(x)` | [`__hash__`](#objects-as-keys) |
| `with x:` | [`__enter__` and `__exit__`](#with) |

As in Python, a list, tuple, dict or set takes an object to be equal to itself without asking `__eq__`: with `x` in it,
`x in xs` is true. Direct comparisons `x == x` and `x != x` ask. When comparing two values that may be `None`,
only two present objects call `__eq__`: two missing values compare equal, and one missing value never equals a present one.
A `float` has no identity, so unlike in Python a NaN is never in a list.

`x += y` assigns the result of `x + y` to `x`. Of the special methods, `__init__` and `__call__` can declare errors.

### Objects as keys

```python
class Tile:
    row: int
    number: int

    def __hash__(self) -> int:
        return hash((self.row, self.number))


def pieces() -> dict[Tile, str]:
    return {Tile(1, 4): "king", Tile(2, 1): "pawn"}
```

`pieces()[Tile(1, 4)]` finds the king. Equal keys need equal hashes. Keep a key unchanged while it belongs to a
dict or set. Store the original value, not its hash, in a file: hashes can change across runs or versions.

## With

```python
class Door:
    name: str

    def __enter__(mutable self) -> Door:
        print("open", self.name)
        return self

    def __exit__(mutable self):
        print("shut", self.name)


def visit(name: str) -> int:
    with Door(name) as door:
        return len(door.name)
```

`visit("front")` prints `open front`, then `shut front`, and returns `5`. `as door` names the result of
`__enter__`. Returning `self` gives the block the object itself.

`__exit__` runs on normal exit, `return`, `break`, `continue` and a raised error. `with a, b:` closes `b` first.
Errors continue to the caller or an `except`; `or stop` ends the program immediately. See also [files](errors.md#files).

To decide whether to commit or roll back, ask for both `failed` and `error`:

```python
class Transaction:
    state: str = "new"

    def __enter__(mutable self) -> Transaction:
        self.state = "open"
        return self

    def __exit__(mutable self, failed: bool, error: Exception | None):
        if failed:
            self.state = "rolled back"
            if error is not None:
                print(str(error))
        else:
            self.state = "committed"
```

| How the block ends | `failed` | `error` |
|---|---|---|
| Normally, including a return, a loop exit or an error handled inside | `False` | `None` |
| An error leaves the block | `True` | The error on its way out |
| A pending wait is cancelled | `True` | `None` unless an inner cleanup failed |

`error` is borrowed for this call only. Keep `str(error)` if you need the message later. A return value is
computed before closing. The manager that entered is the one that closes, even if you replace a list entry
that held it. The method returns nothing: use `except` to handle an error, not `return True`.

An error raised by `__exit__` or `finally` takes the place of a pending return or error. When both fail, the
new error retains the earlier one, separately from its explicit cause. Declare the cleanup error on the
surrounding function or catch it outside the `with`. For an external crate error, use a class of your own,
for example `flush() or raise CloseError("could not flush")`.

In `together`, independent failures are reported in source order, even if one came from a `finally`.
If a **cancelled** branch fails during cleanup, the first such cleanup failure in source order is reported
with the error that triggered cancellation and any other cancellation failures. A cancelled branch finishes
its cleanups without entering its own `except` blocks.

In Rust, `contexts()` reads earlier errors in order. Import the module's `Contexts` trait for IO errors.
A second failure while closing a writer keeps the closing error's kind and display text, but
`raw_os_error()` becomes `None`. If an earlier error cannot travel inside a thread-safe IO error, the
record retains its class name and message instead. In Python, `__exit__` receives the usual exception type,
value and traceback, returns `None`, and keeps earlier errors in `__context__`. An exception whose `__str__`
fails displays as `<exception str() failed>` during cleanup.

---

[The language: all pages](README.md)
