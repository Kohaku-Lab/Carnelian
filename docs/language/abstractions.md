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
sees later changes. The same applies inside a tuple, an enum, an error or a value that might be `None`:
the function remembers the value, including any shared objects it contains. A stored function cannot keep a
name if the same binding can get another value while the function is still in use. Assignments in other
branches do not count if no path leads to them from the function definition. To keep the value of a field
as it is now, pass that value to a function like `adder` first.

A loop can build several functions at once: `[lambda x: x + i for i in range(3)]`. Each remembers its own `i`.
See [differences from Python](../start/from-python.md#what-does-something-else). A name from outside the
loop keeps its binding across turns. If `n` is such a name, write `saved_n = n` inside the loop and keep
`lambda: saved_n` instead of `lambda: n` when the next turn changes `n`.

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

## Actions that change an argument

A rule can store both a condition and an action. The condition reads the score. The action changes the
same result the caller has, so both the function type and the parameter of `add` say `mutable`.

```python
class EventResult:
    score: int = 0


class Rule:
    matches: (EventResult) -> bool
    action: (mutable EventResult) -> None


def add_points(n: int) -> (mutable EventResult):
    def add(mutable result: EventResult):
        result.score += n
    return add


def apply_rules(mutable result: EventResult):
    rule = Rule(lambda r: r.score < 10, add_points(3))
    if rule.matches(result):
        rule.action(result)
```

After `result = EventResult()` and `apply_rules(result)`, the score is `3`. For a lambda that calls
`apply_rules`, write `lambda mutable r: apply_rules(r)`. The expected type does not give an unmarked
parameter permission to change its argument. A read-only function can stand in for an action that
allows a change, but not the other way round. A sorting key must only read its item.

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
| `[T: Equal]` | test equality and membership, also of a class or a list with a `T` in it |
| `[T: Ordered]` | compare, sort, use `min` or `max` |
| `[T: Key]` | use it as a dict key or set item |
| `[T: Shown]` | call `str`, `print` or use an f-string |
| `[T: Shape]` | call the methods of the `Shape` trait below |

A function or class with `T | None` in it, such as `def find[T](items: list[T]) -> T | None`, doesn't take `int | None`
as its `T`: nobody could tell a `None` that was found from nothing. Leave the `None` items out before the call.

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

You can also add methods to built-in types and to types from [Rust crates](../rust/crates.md):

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
Other choices include `Copy`, `Default`, `Eq`, `Hash`, `Ord` and `PartialOrd`. See [For Rust](../rust/README.md) for the
Rust types of arguments, results and fields.

---

[The language: all pages](README.md)
