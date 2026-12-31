# Functions, types and what they share

Start with [the language](README.md) for ordinary functions and classes. This chapter shows how to pass behavior
to a function, customize an object and write one operation for several types.

## Functions as arguments

To choose users by different rules, pass the rule as a function.

```python
class User:
    name: str
    score: float
    active: bool = True


def chosen(users: list[User], test: (User) -> bool) -> list[str]:
    return [user.name for user in users if test(user)]


def is_active(user: User) -> bool:
    return user.active
```

`chosen(users, is_active)` passes the function itself. `chosen(users, lambda user: user.score > 9)` supplies a
one-expression rule at the call site. `(User) -> bool` describes both: one user in, a boolean out. `(str)` describes
a function that takes a string and returns nothing.

For a longer rule, put a `def` inside the caller. It can read surrounding names such as `least`.

```python
def qualifying(users: list[User], least: float) -> list[str]:
    def qualifies(user: User) -> bool:
        if not user.active:
            return False
        return user.score >= least

    return chosen(users, qualifies)
```

`return False` leaves `qualifies`, not `qualifying`. An inner function can omit types when the call site supplies them.

An inner function can call itself. For example, `paths("home", {"home": ["docs", "src"]})` visits the root
and both children and returns `3`.

```python
def paths(root: str, children: dict[str, list[str]]) -> int:
    def count(name: str) -> int:
        if name not in children:
            return 1
        return 1 + sum(count(child) for child in children[name])

    return count(root)
```

A direct call sees the current values of the surrounding names. Each recursive call has its own arguments
and local variables. You can return `count` instead of calling it; the returned function keeps `children`.
If the result type depends entirely on recursive calls, write it after `->`. Call the function directly
inside its body rather than passing it as a callback. Put two functions that call each other at module scope.

## Storing and returning functions

```python
def adder(n: int) -> (int) -> int:
    return lambda x: x + n


def increment(value: int) -> int:
    handlers: dict[str, (int) -> int] = {"next": adder(1)}
    return handlers["next"](value)
```

`adder(1)` returns a function that remembers `1`. `increment(41)` calls that function and returns `42`.
A list, dict or field can hold functions. A stored function keeps what it uses. If that is a list or an object, it
sees later changes. To keep the value of a field as it is now, pass that value to a function like `adder` first.

A loop can build several functions at once: `[lambda x: x + i for i in range(3)]`. Each remembers its own `i`.
See [differences from Python](README.md#differences-from-python).

## Functions that can fail

`type Reader = () -> str raise IoError` describes a function that takes no arguments. Each call returns a
string or raises `IoError`. Passing the function around does not call it.

```python
type Reader = () -> str raise IoError


def retry(read: Reader) -> Reader:
    def attempt() -> str raise IoError:
        try:
            return read()
        except IoError:
            return read() or raise
    return attempt
```

`read = retry(lambda: read_text(path) or raise)` builds the reader. `text = read() or stop` tries once,
then once more if the first read fails. A `Reader` can also be a function that always succeeds. In the
other direction, handle the error in the function before passing it to a caller that expects no errors.
This includes `key=`, `map` and `filter`.

Use `raise IoError, ParseError` for two possible errors. Inside a parameter list, put parentheses around
the whole type: `f: (() -> int raise IoError, ParseError)`. For a return type, write
`def reader() -> (() -> str raise IoError):` to say that the returned function can fail, not `reader`.

A single function can stand in for one that allows more errors. A list cannot: someone could put a
function that raises a new error into the original list. Read one item instead. `f = readers[0]` keeps
the selected function even if the list changes later. Write `Reader` without `own`, `view` or `mutable`.
A stored function needs concrete types and must be callable again. It cannot keep a borrowed object or
hand off a captured value. Export a regular function that calls it to Python, not the `Reader` itself.

## Decorators

```python
def twice(f: (int) -> int) -> (int) -> int:
    return lambda x: f(f(x))


@twice
def advance(x: int) -> int:
    return x + 1
```

`advance(5)` returns `7`. A decorator takes a function and returns a function with the same signature.
The decorator runs once, on the first call. The returned function runs on every call.

`@outer` above `@inner` means `outer(inner(work))`. You can import a decorator, too:
`from .common import twice as repeat` lets you write `@repeat`.

## Building objects

Use the default constructor when callers already have the [fields](README.md#classes). Use `__init__` when the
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
itself a [call that can fail](README.md#errors).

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
stays what it is: its methods, `ticket.KIND`, `print`, `==`, `clone` and `to_json` are those of its own class, while
`Ticket.KIND` is always the one of `Ticket`. A class can have one parent class and several [traits](#traits).

After `if isinstance(ticket, Reduced):`, `ticket` is a `Reduced` and has its fields. Another name may put a different
object into a field meanwhile. So each read of such a place asks again, and stops with its line if the class is
another one by then.

Some places are for one class alone:

- `own Ticket` has just the size of a `Ticket`. Write `Ticket` there to have a pointer, which leads to any ticket.
- A `list[Reduced]` is no `list[Ticket]`, because others could put a `Ticket` into it. Say it where the list is made:
  `tickets: list[Ticket] = [Reduced("Ann", 500)]`. `[Reduced("Ann", 500), Ticket("Bo", 500)]` is one by itself.
- A method with open types, such as `def pick[T](self, one: T) -> T:`, cannot be done in another way by a subclass.

A subclass may have a field that is not shown or compared, such as a function. That is a mistake only where the program
shows or compares any `Ticket`, and the message names that line. Give the subclass a `__repr__` or an `__eq__` then.

A method of a subclass can keep what it gets. It can also give something of the object where the parent gives something
new, as long as nobody changes that through a `Ticket`. If the parent's method says `mutable self`, everybody may.

## Special methods

The operation determines which method runs. For instance, `len(basket)` calls `basket.__len__()`.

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
| `-x`, `abs(x)`, `int(x)`, `float(x)` | `__neg__`, `__abs__`, `__int__`, `__float__` |
| `len(x)`, `if x:` | `__len__`; `__bool__` takes precedence for truth tests |
| `item in x`, `x[i]`, `x[i] = item` | `__contains__`, `__getitem__`, `__setitem__` |
| `for item in x:` | `__iter__`, returning a list |
| `x(arg)` | `__call__` |
| `hash(x)` | [`__hash__`](#objects-as-keys) |
| `with x:` | [`__enter__` and `__exit__`](#with) |

As in Python, a list, tuple, dict or set takes an object to be equal to itself without asking `__eq__`: with `x` in it,
`x in xs` is true. Only `x == x` asks. A `float` has no identity, so unlike in Python a NaN is never in a list.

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
Errors continue to the caller or an `except`; `or stop` ends the program immediately. See also [files](README.md#files).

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

## Generic functions and classes

```python
def largest[T: Ordered](items: list[T]) -> T:
    return max(items)


class Stack[T]:
    items: list[T]

    def push(mutable self, item: T):
        self.items.append(item)
```

`T` means one type throughout a call. `largest([3, 8])` returns `8`; `largest(["a", "b"])` returns `"b"`.
When the arguments don't tell you the type, supply it in brackets: `Stack[int]([])`.

| Bound on `T` | What you can do with a `T` |
|---|---|
| `[T]` | keep it, copy it, return it |
| `[T: Equal]` | test equality and membership |
| `[T: Ordered]` | compare, sort, use `min` or `max` |
| `[T: Key]` | use it as a dict key or set item |
| `[T: Shown]` | call `str`, `print` or use an f-string |
| `[T: Shape]` | call the methods of the `Shape` trait below |

`[T: Key and Shown]` requires both abilities. If a function in another file needs text rather than the original
objects, `str(rows)` represents the list as a whole; `[str(row) for row in rows]` gives one string per item.

## Traits

A trait describes what different types can do. A method with a body provides a default implementation.

```python
trait Shape:
    def area(self) -> float
    def name(self) -> str

    def about(self) -> str:
        return f"{self.name()}: {self.area():.1f}"


class Square(Shape):
    side: float

    def area(self) -> float:
        return self.side * self.side

    def name(self) -> str:
        return "square"
```

`Square(2.0).about()` returns `"square: 4.0"`. A type supplies `area` and `name` and may override `about`.

- `shape: any Shape` accepts any implementation. `list[any Shape]` can mix squares and circles.
- `shapes: list[T]` with `[T: Shape]` keeps one concrete type. Use this when the result should also be a `T`.
- `other: Self` in a trait means another value of the same concrete type. Use such a trait as a bound on `T`.

## Structs and adding methods

```python
struct Circle:
    radius: float


implement Shape for Circle:
    def area(self) -> float:
        return 3.14 * self.radius * self.radius

    def name(self) -> str:
        return "circle"


implement Circle:
    def width(self) -> float:
        return self.radius * 2
```

A `struct` declares fields. `implement Shape for Circle` supplies the trait's methods, while `implement Circle`
adds ordinary methods. `Circle(3.0).width()` returns `6.0`.

You can also add methods to built-in types and to types from [Rust crates](rust.md#rust-crates):

```python
implement int:
    def is_even(self) -> bool:
        return self % 2 == 0
```

`4.is_even()` works in this file. Methods belonging to a trait work wherever the trait is known.

## Distinct types

```python
type EventNo = distinct u64


def following(number: EventNo) -> EventNo:
    return EventNo(int(number) + 1)
```

`following(EventNo(5))` returns `EventNo(6)`. The wrapper prints as `6`, but a plain integer is not an event
number. A distinct type can wrap an integer, float, sized number or string. Use `int`, `float` or `str` to get
the value for calculations. A non-floating distinct value can be a dict key.

## Asking Rust for more

```python
from rust.serde import Serialize


@derive(Serialize)
class Point:
    x: int
    y: int
```

`@derive` asks Rust to implement a trait for the type. It does not change the meaning of the class in Carnelian.
Other choices include `Copy`, `Default`, `Eq`, `Hash`, `Ord` and `PartialOrd`. See [For Rust](rust.md) for the
Rust types of arguments, results and fields.
