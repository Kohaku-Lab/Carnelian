# Functions, types and what they share

How a program says something once for many cases: functions that are given to functions, types that are left
open, traits, classes that are a kind of another, and methods that the language calls. [The language](README.md)
has the rest.

## Functions that are given to others

```python
class User:
    name: str
    score: float
    active: bool = True


def chosen(users: list[User], test: (User) -> bool) -> list[str]:
    return [user.name for user in users if test(user)]


def is_active(user: User) -> bool:
    return user.active


def names(users: list[User], least: float) -> list[str]:
    def is_good(user: User) -> bool:
        if not user.active:
            return False
        return user.score >= least

    return chosen(users, is_active) + chosen(users, lambda user: user.score > 9) + chosen(users, is_good)
```

- `(User) -> bool` is a function that takes a user and gives a bool. `(str)` takes a text and gives nothing.
- What fits there is the name of a function, a `lambda`, or a `def` in another function. A `lambda` is one value on one
  line, as in Python. A `def` has as many lines as it needs, and its `return` leaves that function alone.
  Its types can be left out, as those of a `lambda`: `def is_good(user):` takes what the place where it is used gives it.
- A function in another one looks at the names around it and does not change them. As long as it is used, a name that it
  looks at keeps its value: in Python the function would see the new one.
- What such a function gives is new each time, because whoever calls it cannot know what it looks at. `clone(...)`
  makes it so.
- A function can be kept in a list, dict or field and returned by another function. A stored function may keep
  numbers, texts, bytes and other stored functions. It cannot keep a changing value.
- **Each turn of a loop has its own bindings.** A function stored by `for i in range(3): fs.append(lambda: i)`
  remembers that turn's `i`. Calling the three functions gives `0`, `1`, `2`, not Python's `2`, `2`, `2`. The
  same applies to a local such as `n = i * 2`, to inner functions and to comprehensions. Assigning another value
  to the captured name later in the same turn is a compile error.
- A callback cannot raise an error or take something `mutable`, and a `def` in a function cannot call itself.
  A function is not a key, cannot be compared or printed, and does not cross the Python boundary.

```python
def adder(n: int) -> (int) -> int:
    return lambda x: x + n


def run() -> int:
    handlers: dict[str, (int) -> int] = {"next": adder(1)}
    return handlers["next"](41)
```

In Rust, `test` is an `impl Fn(&User) -> bool`. A stored function like the result of `adder` is an
`std::sync::Arc<dyn Fn(i64) -> i64 + Send + Sync>`. Copying it shares the same immutable function.

## Decorators

```python
def twice(f: (int) -> int) -> (int) -> int:
    return lambda x: f(f(x))


@twice
def advance(x: int) -> int:
    return x + 1
```

`advance(5)` gives `7`. A decorator takes a function and gives one with the same signature. The lines
`@outer` and `@inner` above `def work` stand for `outer(inner(work))`. Rust and Python call the same wrapper.
The name, defaults and documentation of the function below the decorators stay in place.

Write the decorator earlier in the same file. It can return a lambda, the original function or an inner `def`.
Put the work inside the returned function: Rust builds the wrapper once, on the first call. A decorated function
must be a top-level function with concrete types and ordinary read-only parameters, without `raises` or `view`.

## Types that are left open

```python
def largest[T: Ordered](items: list[T]) -> T:
    best = items[0]
    for item in items:
        if best < item:
            best = item
    return best


class Stack[T]:
    items: list[T]

    def push(mutable self, item: T):
        self.items.append(item)
```

`T` stands for one type, whichever a call gives: `largest([3, 8])` is an `int`, and `largest(["a", "b"])` a `str`. The
lines are checked once, for every type that may come. So the first line says what they need:

| Behind the name | What the lines can do |
|---|---|
| nothing | keep it, copy it, give it on |
| `Equal` | `==`, `!=`, and `in` |
| `Ordered` | `<` and the others, `sorted`, `min`, `max` |
| `Key` | use it as the key of a dict, and in a set |
| `Shown` | `str(x)`, `print(x)` and `f"{x}"` |
| a [trait](#traits) | call its methods |

- `[T: Key and Shown]` asks for both. A mistake that comes from a missing word says which one it is.
- The arguments tell what `T` is. Where they cannot, it is said in brackets: `Stack[int]([])`.
- In a type, a class says what it holds: `Stack[int]`.
- A class with an open type is a kind of nothing and has no trait so far.
- `Shown` does not take a `dict`, a `set` or a `tuple` directly. A function from another file accepts `int`, `float`,
  `bool`, `str` and lists of those, even nested. When a function writes a value `one: T`, give it `str(value)`
  to write a whole list of objects as one text. For `rows: list[T]` where each item is written separately, give it
  `[str(one) for one in rows]`.

In Rust these are the same: `pub fn largest<T: Clone + PartialOrd>(items: &[T]) -> T`.

## Traits

A trait says what a type can do. Several types can have it, and each does it in its own way:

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

A method without lines has to be there in every type with the trait. One with lines is there already, and a type may
have its own instead. These lines know only what the trait says, so they call methods of `self` and do nothing else
with it.

| A parameter | It takes |
|---|---|
| `shape: any Shape` | a value of any type with the trait. `list[any Shape]` may hold several types |
| `shapes: list[T]` with `[T: Shape]` | things that are all of one type, which can also come back as that type |

- `other: Self` in a trait means a value of the very same type. Such a trait goes behind an open type, and not
  behind `any`.
- Two values that are `any Shape` cannot be compared or printed; the trait needs a method for that.
- A type in another file that has a trait keeps nothing that its methods are given, unless one in the file of the trait
  does so too. The message offers `clone(...)`.

In Rust it is a `trait`, and a type of Rust can have it, too. `any Shape` is a `&dyn Shape` as a parameter and a
`Box<dyn Shape>` where it is kept.

## Structs, and adding methods

A `struct` only holds things. It is used like a class, and says nothing but its fields:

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

`implement` adds methods to a type of the same file, and also to `int`, `float`, `bool`, `str`, `bytes` and types of
crates:

```python
implement int:
    def is_even(self) -> bool:
        return self % 2 == 0
```

Then `4.is_even()` works in this file. Methods that belong to a trait work wherever the trait is known. A type
of another `.crn` file gets its methods there.

## Classes that are a kind of another

```python
class Ticket:
    holder: str
    price: float

    def cost(self) -> float:
        return self.price

    def line(self) -> str:
        return f"{self.holder}: {self.cost():.2f}"


class Reduced(Ticket):
    part: float = 0.5

    def cost(self) -> float:
        return super().cost() * self.part
```

- `Reduced` has the fields of `Ticket` before its own, and its methods. One with the same name takes the place of the
  one above, takes and gives the same, and is also what `line` calls. `super().cost()` is the one above.
- `ticket: Ticket` takes a ticket and nothing else. `ticket: any Ticket` takes every kind of it. Its fields can be
  looked at then; a method changes them.
- A class is a kind of one class. What several share beside that is a trait: `class Reduced(Ticket, Printed)`.
- A class can also be a kind of one imported from another file (`from .animals import Animal`), across as many files as
  needed. Methods inherited from another file cannot use names that stay in that file (starting with `_`) or a `rust:`
  body; override such a method, or make the helper public. An error is a kind of `Exception` alone, and Python does not
  get a class that is a kind of another so far.

In Rust each kind is a `struct` of its own that has everything. `any Ticket` is a trait, `AnyTicket`.

### How an object begins

A class takes a value for each field. Where the fields have to be worked out first, `__init__` says what it takes
instead:

```python
class Chair:
    row: int
    letter: str

    def __init__(self, place: str):
        parts = place.split("-")
        self.row = int(parts[0]) or stop
        self.letter = parts[1]
```

The fields stand above with their types, and every way through the lines gives each of them a value. Before that there
is no object, so nothing else can be done with `self`. Once every field has a value, including defaults,
`__init__` can call its methods, pass `self` to a function or end with `return`. The methods and functions can change
that object. `super().__init__(...)` gives the fields of the class above their values. It can raise an error, and
then making an object can fail as every other call can.

## Methods that the language calls

| Method | Called by |
|---|---|
| `__str__(self) -> str` | `print(x)`, `str(x)`, `f"{x}"` |
| `__repr__(self) -> str` | the same where there is no `__str__`, and a list that has it inside |
| `__eq__(self, other: Same) -> bool` | `==`, `!=`, `in`; without it, two are equal when all fields are |
| `__lt__(self, other: Same) -> bool` | `<`, `>`, `sorted`, `min`, `max` |
| `__le__(self, other: Same) -> bool` | `<=`, `>=` |
| `__add__`, `__sub__`, `__mul__`, `__truediv__`, `__floordiv__`, `__mod__`, `__pow__` | `+`, `-`, `*`, `/`, `//`, `%`, `**`, with any type on the right |
| `__neg__(self)` | `-x` |
| `__hash__(self) -> int` | `hash(x)`, and a dict or a set that has it as a [key](#objects-as-keys) |
| `__len__(self) -> int` | `len(x)`, and `if x:` |
| `__bool__(self) -> bool` | `bool(x)`, `if x:`, `and`, `or`, `not` |
| `__int__(self) -> int`, `__float__(self) -> float`, `__abs__(self)` | `int(x)`, `float(x)`, `abs(x)` |
| `__contains__(self, item) -> bool` | `item in x` |
| `__getitem__(self, at)`, `__setitem__(mutable self, at, value)` | `x[at]`, `x[at] = value` |
| `__iter__(self) -> list[T]` | `for item in x`; it gives a list |
| `__call__(self, ...)` | `x(...)` |
| `__enter__(mutable self)`, `__exit__(mutable self)` | [`with`](#with) |

- `x += y` is `x = x + y`, and the name then means the new one.
- `__lt__` says what `<` and `>` do, and not what `<=` does. `__le__` says that, or a program writes `not b < a`.
- No line says what happens when such a method fails, so none of them raises an error, except `__init__` and `__call__`.
- In Rust they have names that say the same: `plus`, `is_less`, `text`. `==` and `{}` work there, too.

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

`hash(x)` makes a number of an `int`, a `bool`, a `str`, `bytes`, a tuple of these, or an object with `__hash__`. A dict
looks for a key by this number, and then asks `==`. So two that are equal need the same number.

A dict no longer finds a key that was changed. As everywhere, a change that somebody else would see is refused: when `tile`
is a key and the dict is still used, `tile.row = 2` asks for `clone(tile)` before. The number of a text is another one in each
version of Rust, and in each run of Python, so keep none in a file.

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

`__enter__` is called before the lines, and `__exit__` behind them, whichever way they are left: at their end, by
`return`, `break`, `continue`, or with an error. The name behind `as` means what `__enter__` gives. When that is
`self`, it is the object itself. `with a, b:` ends `b` first.

[Files](README.md#files), and what else [Rust brings along](README.md#what-rust-brings-along) that closes itself, can stand
behind a `with` as they are.

`__exit__` takes nothing and cannot stop an error, which goes on to its `except`. `or stop` ends the program at
once, without it.

## Asking Rust for more

`@derive(Default)` above a class, a struct or an enum lets Rust derive a trait of its own: `Copy`, `Default`, `Eq`,
`Hash`, `Ord` or `PartialOrd`. `Copy` requires every field and every part of an enum to be `Copy` too. It does not
change which values a function borrows. When all fields support `Eq`, the compiler derives it automatically for
ordinary equality. A float has only `PartialEq`, and `Eq` alone does not make a class a dict key.

A trait of a crate is taken from there first:

```python
from rust.serde import Serialize


@derive(Serialize)
class Point:
    x: int
    y: int
```

It is there for Rust that uses the class. In the language it changes nothing.
