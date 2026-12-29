# The language

What the compiler understands today. [Functions, types and what they share](abstractions.md) goes on with `lambda`, open
types, traits, classes that are a kind of another, methods such as `__add__`, and `with`.
[The grammar](grammar.md) holds every form there is, and [the standard library](../library/README.md) what a program can
take from it.

```python
class User:
    name: str
    score: float
    active: bool = True


def top_names(users: list[User], limit: int = 10) -> list[str]:
    active = [u for u in users if u.active]
    active.sort(key=lambda u: u.score, reverse=True)
    return [u.name for u in active[:limit]]
```

## Functions

- Each parameter has a type. Without `->` a function gives nothing back.
- A parameter may have a default, which is written out: a number, a text, `True`, `False`, a list
  of these, one of an enum, or a [constant](#names-of-the-whole-file). A call can say what an argument is for: `top_names(users, limit=3)`.
- A name that begins with `_` stays inside its file; every other function, class and field is public
  in Rust, and what is public may not show a type that stays. Rust has no defaults, so a caller there gives every value.

- A text on the first line says what a function does, as in Python. It is there in Rust as `///`, and in Python
  as `__doc__`. A class and a whole file can have one too. `#` begins a comment that stays here.
- `carnelian run FILE.crn` runs the function `main()` of a file. What stands behind the file goes to the program, where
  `args()` of [`std.env`](../library/README.md#stdenv) gives it. Like `cargo run`, it builds soon and runs slowly. To see how
  fast a program is, build it in a project with `--release`.
- A function `test_...()` that takes and gives nothing is run by `cargo test`, and `assert` says in it what has to be. It
  is only there for that, so only another test can call it.

### Extra arguments and names

```python
def total(base: int, *items: int, scale: int = 1, **options: int) -> int:
    return (base + sum(items) + options.get("extra", 0)) * scale
```

- `total(1, 2, 3, scale=2, extra=4)` gives `20`. Each `*items` argument is an `int`; inside the function
  `items` is a read-only `list[int]`. Extra named values form a `dict[str, int]` named `options`.
- After `*items` names are required. `def show(text: str, *, width: int):` requires `width=` without collecting
  extra values. `**options` is always last. Neither collection has a default or a `mutable` or `take` mode.
- `total(1, *numbers, **extras)` gives the items and entries separately. Use written lists, tuples or dictionaries
  with literal keys to fill fixed parameters. A variable number of arguments needs a starred parameter. If the
  names in `extras` include a fixed parameter or an argument already given, the call stops. `print(*xs, sep=", ")`
  prints the items with a separator between successive ones.
- Python sees the same parameters. Rust passes every parameter in declaration order:
  `total(1, &[2, 3], 2, &carnelian_std::Dict::from([("extra".to_owned(), 4)]))`. `*items` alone needs no crate.

## Classes

A class holds fields and has methods. `User("ann", 1.5)` makes an object, with the defaults where a
value is missing; each object gets defaults of its own. In Rust it is a `struct` with a function `new`.

```python
class Item:
    LIMIT = 100
    name: str
    count: int = 0

    def add(mutable self, n: int):
        self.count += n

    def label(self) -> str:
        return f"{self.name}: {self.count}"
```

A line without a type (`LIMIT = 100`) belongs to the whole class and never changes, read as `Item.LIMIT` or
`self.LIMIT`; a line with a type (`count: int = 0`) is a field of each object. Inside a class body (other constants,
field defaults, and method parameter defaults), constants declared above on the class or inherited from a parent take
precedence over file-level constants with the same name—unlike Python, a subclass body may use inherited constant names
directly and `Item.LIMIT` works inside `Item`. Inside a method body, a bare name still refers to the file; read class
constants as `self.LIMIT` or `Item.LIMIT`. In Rust a plain or text class constant is an associated `const`, and a
container constant is a lazy method on the type.

`@staticmethod` marks a method without `self`, and `@classmethod` takes `cls` to build an instance (`cls(...)`), read a
constant (`cls.LIMIT`), or call another class method (`User.parse(text)`). Both work on classes, enums, and
`implement Type:`, and an inherited `@classmethod` binds `cls` to the subclass.

A class can say in `__init__` how an object begins, be a kind of another class, and say what `+`, `len` or `print` do
with it. A `struct` is a class that only holds things. All of that is in
[functions, types and what they share](abstractions.md).

## Unions

`int | str` holds an integer or a string. Give it a name if you use it often:

```python
type Id = int | str


def label(key: Id) -> str:
    match key:
        case int(n):
            return str(n + 1)
        case str(text):
            return text.upper()
```

A `match` must cover every alternative. With `if isinstance(key, int):`, `key` is an `int` in the branch and a
`str` in the `else`. Write the alternatives on a mixed list: `keys: list[Id] = [1, "tea"]`.
For a class, `case User(name):` binds its field, `case User():` tests its type, and `case User() as user:` names the object.
Printing and equality use the value itself: `1` equals `1.0`, not `"1"`.

## Enums

An enum is for a value that is one of several kinds. Each line names a kind, with what it holds, or nothing.

```python
enum Shape:
    Circle(radius: float)
    Rectangle(width: float, height: float)
    Point

    def area(self) -> float:
        match self:
            case Shape.Circle(r):
                return 3.14 * r * r
            case Shape.Rectangle(width, height):
                return width * height
            case Shape.Point:
                return 0.0
```

- `Shape.Circle(2.0)` makes one, and `Shape.Point` is one. In Rust it is an `enum` with the same names.
- An enum can also hold constants (`LIMIT = 10`), read as `Shape.LIMIT` or `shape.LIMIT`.
- What a kind holds is there only in a `match`, because the value may be of another kind.
- `==` compares two of them. One that holds only what can be a key can be a key itself. An enum has no order unless
  it defines `__lt__`, which also gives it `sorted`, `min`, `max` and the `Ordered` bound. It is always true, so
  asking is an error, unless it has `__bool__`.
- A kind can hold others of the same enum, by itself or in a list or a dict. With `| None`, in a tuple, or by way of
  another enum, it cannot so far.

## Match

`match` looks at a value and does what stands behind the first case that fits:

```python
def answer(words: list[str]) -> str:
    match words:
        case []:
            return "Say something."
        case ["go", "north" | "south" as where]:
            return f"You go {where}."
        case ["take", *things] if len(things) > 1:
            return "One thing at a time."
        case [verb, *_]:
            return f"Nobody knows how to {verb}."
```

| Case | It fits |
|---|---|
| `0`, `"go"`, `True`, `None`, `b"x"` | that value |
| `name` | everything, which then has this name |
| `_` | everything |
| `a \| b` | what one of both is for |
| `[first, *rest]` | a list that is long enough |
| `(x, 0)` | a tuple, part by part; `match a, b:` looks at two values |
| `Shape.Circle(r)`, `Shape.Rectangle(width=w)` | that kind of an enum; `Shape.Circle()` whatever it holds |
| `case as name` | the same, and the whole has a name |
| `... if condition` | when the condition is true, too |

- **Every value has a case.** One that is missing is a compile error that names it, and so is a case that nothing can
  come to. Where a condition stands behind a case, another one has to be there for when it is false.
- `x = match shape:` gives a value, and so does `return match shape:`. Each case has one behind it: `case 0: "none"`.
- A name in a case is the thing itself: `points.append(1)` changes the enum or the list that it is in. A case that
  does so, and the conditions beside it, cannot look at the whole; take what they need before the `match`.
- A name alone is never a constant. `case Point:` would be a new name for any shape, so it is refused.
- A case does not look into an object so far, nor into a list or an enum of the same kind that stands inside of another
  value. Give it a name, and `match` that.

## What a function changes

A parameter is only looked at. A function that changes what it is given says `mutable`, and so does a
method that changes its object. The caller sees the change, as in Python.

```python
def restock(mutable items: list[Item], n: int):
    for item in items:
        item.add(n)
```

Without the word it is a compile error that offers it. A number or a text never changes, so it cannot be
`mutable`; give the new one back instead. `take` says that a function keeps what it is given. It can
save a copy, and never changes what a program does.

A method that changes a new object can be called directly if you use its result, as in
`roll = Rng(42).inclusive(1, 6)`. If you need the changed object instead, give it a name before the call.
A `mutable` argument to a function still needs a name or a place inside a named value.

## Types

| Type | Values | In Rust |
|---|---|---|
| `int` | -9223372036854775808 to 9223372036854775807 | `i64` |
| `float` | as in Python; an `int` may stand where a `float` is wanted, and becomes one: `1.0` | `f64` |
| `bool` | `True`, `False` | `bool` |
| `str` | text in `"` or `'`, or in `"""` on several lines | `String`, `&str` as a parameter |
| `list[T]` | `[a, b]` | `Vec<T>`, `&[T]` as a parameter |
| `dict[K, V]` | `{"a": 1}`; a [key](#dicts) never changes | `carnelian_std::Dict<K, V>` |
| `set[T]` | `{1, 2}`, `set()` | `carnelian_std::Set<T>` |
| `tuple[A, B]` | `(1, "a")`, up to 8 values | `(A, B)` |
| `bytes` | `b"\x89PNG"` | `Vec<u8>`, `&[u8]` as a parameter |
| `u8`, `u16`, `u32`, `u64`, `usize`, `i8`, `i16`, `i32`, `f32` | [numbers with less room](#bytes-bits-and-small-numbers) | the same |
| `T \| None` | a `T`, or `None` | `Option<T>`, `Option<&T>` as a parameter |

## Numbers

`+`, `-`, `*`, `/`, `//`, `%` and `**` give what they give in Python: `7 / 2` is `3.5`, and `-7 // 2` is
`-4`. A result that does not fit into `int` stops the program and names the line, and so does a division
by zero or an int to a power below 0. `int(1.9)` leaves out what is behind the point, `round(x)` gives the
nearest int, and `float(n)` makes a float. `pow(a, b)` means `a ** b`, and `divmod(a, b)` gives `(a // b, a % b)`
with each argument evaluated once. `bool(x)` asks the same question as `if x:`. Like a list or text, bytes can be
repeated: `b"ab" * 2` gives `b"abab"`.

`|`, `&`, `^`, `<<` and `>>` work on the bits of ints. `0xff`, `0o17`, `0b101` and `1_000` are ints too.

## Lines that decide

`if`, `elif`, `else`, `while`, `for`, `break`, `continue` and `pass` are those of Python.

`if (n := len(xs)) > 3:` computes `len(xs)` once. Both branches and the lines below know `n`. Only the first
value in an `if` or `elif` condition may take a name this way. An `elif` binds only if its test is reached.
The brackets may go when the name gets the whole test: `if user := find(name):`.

- `for` goes through a list, the characters of a text, the keys of a dict, `d.items()`, `d.values()`,
  `range(...)`, `reversed(xs)`, `enumerate(xs)`, `enumerate(xs, start=1)` and `zip(xs, ys)`, and an object that has `__iter__`. These can stand in each other:
  `for i, (a, b) in enumerate(zip(xs, ys)):`.
- A name that gets its first value in every branch has one after the `if`. One that gets it in only some
  has none, and using it is a compile error.
- `:` may have one line right behind it: `if n < 0: return 0`.
- A loop cannot make longer or shorter what it goes through. `for x in xs[:]` goes through a list of
  its own.

## What is true

- `==`, `!=`, `<`, `<=`, `>`, `>=` compare values of one type, and an int with a float as they are,
  without rounding. `0 <= a < 3` works as in Python. `is` does not exist.
- `x in xs` looks into a list, `key in d` into a dict, `"a" in text` into a text; `not in` turns it around.
- `0`, `0.0`, `""`, `[]` and `{}` count as False. An object is always true, so asking is an
  error, unless it has `__bool__` or `__len__`.
- `and`, `or` and `not` work as in Python. `a or b` gives one of both, so both have the same type.
- `a if condition else b` chooses.

## Names

`x = 1` gives a name a value, and `x: float = 1` says the type too. A name keeps the type it has
first. An empty list needs one: `xs: list[int] = []`.

`a, b = 1, "x"` gives several at once, and so does `for name, count in pairs:`. The right side is worked out first, so
`a, b = b, a` lets two names change places, and `xs[i], xs[j] = xs[j], xs[i]` two items. There are as many names as
values, and both are known before the program runs.

### Names of the whole file

```python
LIMIT = 60 * 60
VOWELS = {"a", "e", "i", "o", "u"}

type Row = list[float]
```

- A value at the left edge is there in the whole file and never changes. It is written out, or made of others above
  it. In Rust a number is a `const`, a text a `&str`, and everything else is made when it is needed first.
- `low, high = 1, 10` gives several names values at once. Write out as many values as names. They can use names above this line, not each other.
- Objects made from fields and their defaults can be constants too: `ORIGIN = Point(0, 0)`. A class with a custom
  `__init__` needs a function instead. Like other constants, an object and its fields cannot change.
- To change something like it, take a copy: `own = clone(VOWELS)`.
- `type` gives a type another name. With `distinct` it makes a **new type** instead.

```python
type EventNo = distinct u64
type Code = distinct str


def following(no: EventNo) -> EventNo:
    return EventNo(int(no) + 1)
```

A distinct type holds an `int`, a `float`, a number of a given size, or a `str`. Make one with `EventNo(5)` or
`Code("ready")`. It prints as the value inside. Only two of the same type can be compared. For arithmetic take
the value out first with `int(no)` or `float(reading)`; `str(code)` gives the text. The range checks of a sized
number still apply. Except for floats, distinct values can be keys in a dict and members of a set.

Rust gets a tuple struct, `pub struct EventNo(pub u64);`. A function or field exported to Python takes and gives
an ordinary number or string. The distinct type needs no `export` line.

## Tests of type

`isinstance(shape, Shape.Circle)` asks which variant an enum holds. `isinstance(pet, Dog)` looks at the concrete
class of an `any Animal` or an `any Named` value. A test against a class counts all its subclasses, even those in other files.
For `n: int | None`, `if isinstance(n, int):` tells the lines inside that they have an int, even if it is zero.
A test whose answer is already known from the type is a compile error.

## None

`User | None` says that there may be no user. Only then can a value be `None`, and nobody can use it before the
program asks:

```python
def greet(user: User | None) -> str:
    if user is None:
        return "Hello, whoever you are"
    return f"Hello, {user.name}"
```

- `if x is not None:`, `if x:`, `a if x is not None else b`, `while`, `and`, `or` and the `if` of a comprehension
  all count. After an `if x is None:` that leaves, the lines behind it know too.
- Fields like `self.head` and `a.b.c` count too, until something changes them or their owner.
- `x or 0` gives the second value for `None`, and also for whatever else counts as false, as in Python.
  `x or raise Missing("x")` and `x or stop` work the same way.
- `None` alone does not say what else there may be, so the first line does: `best: int | None = None`.
- A class can hold an optional field of its own type, such as `next: Node | None = None`. A parameter that may be
  `None` cannot be `mutable`.

## Lists

- `first, *rest, last = xs` gives `rest` a new list of everything between the two ends. The source is a list or tuple.
  The `*` may stand on any one name. Too few items stop the program before any assignment; for a tuple the compiler
  checks the length and that the middle items have one type. Declare the type above for an empty tuple remainder.
- `[0, *xs, 10]` puts all the items of `xs` between `0` and `10`. `[*xs]` makes a new list.
- `[u.name for u in users if u.active]` makes a list from another.
- `[x for row in rows if row for x in row if x > 0]` goes through each nonempty row, then its positive items.
  Up to 16 `for` clauses can follow each other in a list, set, dict or generator. Each `if` applies before the next `for`.
- `xs[0]` and `xs[-1]` give an item, or stop the program when there is none. `xs[1:]`, `xs[:-1]` and
  `xs[a:b]` give a new list and never stop.
- `xs[0]` and `xs[-1]` give an item, or stop the program when there is none. `xs[1:]`, `xs[:-1]`,
  `xs[a:b]` and `xs[::2]` give a new list and never stop (except step `0`).
- `len(xs)` counts the items; `len(text)` counts characters.
- `append`, `extend`, `insert`, `pop`, `remove`, `clear`, `reverse`, `index`, `count` and `copy` work as in Python,
  and so do `xs[0] = x`, `xs[1:3] = ys`, `del xs[1:3]` and `xs += ys`. `xs + ys` and `xs * 2` give a new one.
- `list(...)` and `sorted(...)` make a new list of anything that `for` goes through.
- `xs.sort()` puts a list in order, `key=lambda u: u.score` says what to compare, and `reverse=True`
  turns the order around. `sorted` takes the same. Objects have an order when their class has `__lt__`. Items that are equal stay as they were. A `float`
  that is NaN has no order and stops the program.

## Dicts

- `{**prices, "tea": 3}` makes a new dict from all the entries of `prices` and then sets `tea` to `3`.
  A repeated key keeps its place and takes its last value.
- `{"a": 1}` makes a dict, and `{u.name: u.score for u in users}` makes one from a list.
  Its keys stay in the order in which they came.
- `d[key]` gives a value, or stops the program when the key is not there. `d.get(key, 0)` gives the
  second value then, and `d.get(key)` gives `None`.
- `d.setdefault(k, []).append(x)` appends in place, starting a new list when the key is missing. The same works in
  three consecutive lines: `items = d.get(k, [])`, `items.append(x)`, `d[k] = items`. Use the same named dict and
  key, a simple value for `x`, and a fresh temporary `items` that is not used elsewhere.
- `d[key] = value`, `d[key] += 1`, `d.setdefault(key, default)`, `d.update(other)`, `d |= other`,
  `d.pop(key)`, `d.pop(key, default)`, `d.popitem()`, `del d[key]` and `d.clear()` change it.
- `a | b` makes a new dict with entries from both (the right side wins on shared keys), and
  `d.copy()` makes a shallow copy.
- In `for key in d:` the entry of this `key` may get another value. Any other `d[...] = ...` might add a key, where Python
  stops; `for key in list(d):` goes through the keys that were there.
- A key is an `int`, a `bool`, a `str`, `bytes`, or a tuple or an enum of such things. A `float` is none, because two that
  look equal may differ. An object is one when its class has [`__hash__`](abstractions.md#objects-as-keys).

## Sets

- `{1, 2}` holds each value once, `set()` holds none, and `set(xs)` takes them from a list. What can be a key of a
  dict can be in a set. They stay in the order in which they came.
- `x in s` looks it up at once. `a & b`, `a | b`, `a - b` and `a ^ b` make a new one (as do `union`, `intersection`,
  `difference` and `symmetric_difference`), `a <= b`, `a < b`, `a >= b`, `a > b`, `issubset`, `issuperset` and
  `isdisjoint` compare sets, `s.copy()` copies one, and `{len(w) for w in words}` makes one from a loop.
- `s.add(x)`, `s.discard(x)`, `s.remove(x)`, `s.pop()`, `s.update(xs)`, `s.intersection_update(other)`,
  `s.difference_update(other)`, `s.symmetric_difference_update(other)` and `s.clear()` change it. `remove` stops
  the program when the value is not there, and `pop` stops when the set is empty.

## Tuples

`(1, "a")` holds a few values that belong together, each with its own type. `return low, high` gives two, and
`low, high = ends(xs)` takes them apart. `t[0]` is a part; the number is written out, because each part has its own
type. A tuple never changes. Two are ordered by their first part, then by the next.

## Texts

- `f"{name!r}"` includes quotes and escapes around a text. `f"{name=}"` includes `name=` and then its representation;
  spaces inside the braces are kept. A format after `=` uses the ordinary value unless you write `!r` too.
  What cannot be seen is escaped as in Python. A character that Unicode has not assigned yet is written as it is.
- `f"{name}: {score:.2f}"` writes values into a text. Behind the `:` may stand what fills up, `<`, `>` or
  `^`, a width, `,` for the thousands, and digits with `f` or `%`: `{x:>10}`, `{n:05}`, `{part:.1%}`.
- In `r"\S+"` a backslash is a letter like any other, which patterns and paths of Windows need.
- Texts standing side by side join into one: `"hello " "world"` is `"hello world"`, and so are
  adjacent `f"..."` or `b"..."` literals (including across lines inside parentheses).
- `a + b` joins two texts and `"-" * 20` repeats one. `str(x)` writes any value as text.
- There are `split`, `splitlines`, `join`, `strip`, `lower`, `upper`, `title`, `capitalize`, `replace`,
  `startswith`, `endswith`, `removeprefix`, `removesuffix`, `find`, `index`, `count`, `zfill`, `ljust`, `rjust`,
  `center`, `isdigit`, `isalpha`, `isspace` and `chars`.
- `text[0]` and `text[1:3]` count characters (not bytes), as in Python; `carnelian explain` notes that indexing a text
  walks UTF-8 characters from the start.
- `ord("é")` gives `233` and `chr(233)` gives `"é"`. `ord` also accepts one byte; `chr` requires a Unicode scalar.
- `input()` and `input("Name: ")` read one line without its line end and raise `IoError` on failure or at end of input.
- `print(a, b)` writes a line. `print(a, b, sep=", ", end="!")` changes the separator and the ending. A list, a dict and an object look as they do in Python: `[1, 2]`,
  `{'tea': 4.5}`, `Item(name='tea', count=3)`.

## Bytes, bits and small numbers

`b"\x00a"` is data. `data[0]` is an int, `data[1:3]` and `a + b` are bytes, and `for one in data:` goes through ints.
`text.encode()` gives the bytes of a text; `data.decode()` gives the text, or raises `ParseError`. `data.hex()` writes the
digits, `bytes([1, 2])` makes some from ints, and `read_bytes` and `write_bytes` go to a file.

`u8`, `i32`, `f32` and the like say how much room a number has where it is kept: in a list, in an object, or on the way
to Rust. Once it is read it is an `int` or a `float`, so nobody meets a sum that does not fit into a byte. To keep one
again the program says so: `sizes.append(u8(n))` stops when `n` does not fit, and `x: u8 = 300` is a compile error.

## Several values

`sum`, `min`, `max`, `any` and `all` take a list or a comprehension without its brackets:
`any(u.active for u in users)`. `min` and `max` also take several values, and a `key` as `sorted` does:
`max(users, key=lambda user: user.score)`. With one iterable, `min(xs, default=0)` and `max(xs, default=None)`
give the default when there is no item. The default is evaluated even when the iterable has items.

`map(f, xs)` gives `f(x)` for each item, `filter(test, xs)` keeps the items for which `test(x)` is true, and
`filter(None, xs)` tests the items themselves. Both take one iterable and a function name or a one-argument `lambda`.
Like `zip`, they work one item at a time. Use `list(map(f, xs))` to keep them all. For a function that changes its
arguments, can raise an error or gives mutable objects, write a comprehension or a loop.

## Two names for one list

`b = a` gives a list a second name, as in Python: after `b.sort()` both are sorted. The same holds for a
field, `items = bag.items`, and for an item, `row = rows[0]`. A number or a text cannot change, so there is
nothing to notice.

A list that is in two *places* is something else. In Python, `rows.append(row)` puts the same list into
`rows` that is `row`; in Rust each place has its own. Nobody can tell until one of them changes while the
other is still used, and then it is a compile error. The way out is a value of your own:

```python
rows.append(clone(row))
row.append(1)
```

`clone(x)` copies `x` with everything in it.

### What is copied

Copies are made for you where two places keep the same thing, and they never change a result. When a program should be faster,
`carnelian explain shop.crn` names each of them, with the reason and, where a word is enough, with the way around it:

```log
shop.crn:14:27: copy: `user` is copied
   |
14 |         self.users.append(user)
   |                           ^^^^
   = why:               it belongs to whoever calls this
   = to get it instead: take user: User
```

- `take` before a parameter says that the function keeps what it is given. Whoever calls it gives the value away when it is not
  needed there any more, and nothing is copied.
- `-> view T` says that a function gives something to look at, which stays where it is. See [below](#results-to-look-at).
- A copy in a loop is marked, because it is made in each turn.
- Numbers and other small values are not listed: to copy them costs nothing.
- A name for a part of something that the function only reads is a reference: `best = self.cards[0]`, and `best = card` in a
  loop behind it. The copy is made where the part is returned or put somewhere, and only there.

### Results to look at

A function that gives a part of what it was given has to copy it, because a result belongs to whoever called. With `view` before
the type it lends that part instead, and nothing is copied:

```python
class Queue:
    events: list[Event]

    def waiting(self) -> list[view Event]:
        return [one for one in self.events if one.is_waiting]

    def first(self) -> view Event | None:
        return self.events[0] if self.events else None
```

- `view T` is one value, `view T | None` one or none, and `list[view T]` a new list with such items. In Rust they are `&T`,
  `Option<&T>` and `Vec<&T>`.
- Whoever calls the function writes nothing else than before. Where the value is only looked at, it stays a reference. Where it is
  kept, or what it is in changes later, a copy is made there, so the result of a program is the same with and without `view`.
- What is returned has to be a part of `self` or of a parameter: a field, an item, what another `view` gives, or a name for one of
  these. A text that is written out is one, too. Something that is made in the function is not, and that is a compile error.
- For `list[view T]` a new list may be filled bit by bit, with `append`, `extend` or `insert`, as long as everything in it is such
  a part. It can be put in order and joined with another one by `+`.
- Numbers and other small values are always copied, so there is no `view int`.
- For Python the result is a value of its own, as every other.

## Errors

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raises ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise
```

A function says in its first line which errors it `raises`. Whoever calls it says what happens then,
or the program is not compiled:

| | |
|---|---|
| `load(path) or raise` | the error goes on to the caller |
| `load(path) or raise ConfigError("...")` | this error goes to the caller, and the first is its cause |
| `load(path) or stop` | the program ends and names the line, the error and its causes |

- One of these is for every call before it: `int(a) + int(b) or raise`.
- Where nothing can fail, it is for a value that counts as False: `name or raise NotFound()`.
- `raise ConfigError("...")` on a line of its own raises one.
- `class E(Exception):` is an error. Without fields it holds a message; with fields it holds those.
- `int(text)` and `float(text)` raise `ParseError`. `read_text(path)` and `write_text(path, text)`
  raise `IoError`.

### Files

```python
def shouted(source: str, target: str) raises IoError:
    with (open(source) or raise) as old, (open(target, "w") or raise) as new:
        for line in old or raise:
            new.write(line.upper()) or raise
```

- `open(path)` reads a text, `open(path, "w")` writes a new one, and `"a"` writes behind what is there. The path is a `str`
  or a `PathBuf`. It is always UTF-8, and `encoding="utf-8"` may say so.
- `file.read()` gives what is left, and a loop gives line after line, each with its `\n`. Every kind of line end is read as
  `\n`, as in Python, and written as it stands, on Windows too.
- `or raise` and `or stop` stand in brackets before `as`: `with (open(path) or raise) as file:`. Without them the line would
  read as if it raised something `as file`, and it is refused.
- A file is only there in the lines of its `with`. It is closed however they are left, except by `or stop`.
- What was written last may turn out not to fit when the file is closed. That is an error like any other: `or raise` behind
  `open(...)` is for the closing, too.
- `read_text(path)` and `write_text(path, text)` do all of it at once, and `read_bytes` and `write_bytes` do it for bytes.

### Doing something about it

```python
def total(prices: dict[str, float], name: str, count: str) -> str:
    try:
        price = find(prices, name) * int(count)
    except Missing as error:
        return f"there is no {error.name}"
    except ParseError:
        return "how many?"
    else:
        return f"{price:.2f}"
    finally:
        print("done")
```

- The lines go on at the `except` for the error, as in Python. In a `try` a call needs no `or raise` when an `except`
  is for each of its errors; `or raise E(...)` and `raise E(...)` go to that `except`, too.
- An error that no `except` is for is a compile error, unless the function `raises` it. So is an `except` for an error
  that cannot come.
- `except (A, B) as error:` is for both, and `except Exception as error:` for every one. The error can then be
  written as text.
- In an `except`, `raise` lets the same error go on. Another error that is raised there has the first as its cause;
  `raise E(...) from error` says so, and `from None` leaves it out.
- `finally` is done on every way out, also by an error that goes on to an `except` further out. It cannot leave by a way of its own, and `or stop` does not come by it.
- What a program does wrong, such as `xs[9]`, is no error, and no `except` is for it.

In Rust such a function gives a `Result`. One error stands for itself, `IoError` is `std::io::Error`,
and several become an `enum` named after the function, here `LoadPortError`.

What a program does wrong is no error to handle: a number that does not fit or a place that is not in
the list stops the program.

`assert total == 10` stops the program on failure and shows the expression and the two values.
A compound condition shows the expression. Give your own message instead with `assert xs != [], "there has to be one"`.
Unlike Python with `-O`, Carnelian keeps assertions even in optimized builds. No path continues past `assert False`.

## Several files

```python
from .shapes import Circle, area as size_of
from ..text.boxes import framed
from std.math import sqrt
from std.encoding.hex import encode as as_hex
```

- `.shapes` is `shapes.crn` beside this file, `.text.boxes` is `text/boxes.crn`, and one more point goes a folder up.
- `std.` starts at [the standard library](../library/README.md), which comes with the compiler. A file in the project can
  have the same name: only `from .math import ...` looks in the folder beside this file.
- Functions, classes, enums, errors, constants and names for types can be taken. `as` gives another name.
- A name that begins with `_` stays in its file, also that of a field or a method. A field like that with a default is none
  of what another file, Rust or Python gives to make the object. Two files cannot take names from each other; what both need goes
  into a third one.
- `carnelian run` finds the files that a program needs. In Rust each is a module, and one uses the other by its path:
  `super::shapes::Circle`.

## Rust in a program

A function can be written in Rust. Its first line says what it takes and gives, so a reader can skip the rest.

```python
def energy(data: list[float]) -> float:
    """The sum of all squares."""
    rust:
        data.iter().map(|x| x * x).sum()
```

- `rust:` is all that a function does. The parameters have the types of Rust that the tables above name: `data`
  is a `&[f64]`, and a `mutable` list is a `&mut Vec<f64>`. With `raises` the Rust gives a `Result`.
- What such a function gives is new, and what it takes as `mutable` counts as changed.

## Rust crates

A file takes types and functions from Rust crates at its top:

```python
from rust.regex import Error as RegexError, Regex


def numbers(text: str) -> list[int] raises RegexError, ParseError:
    number = Regex("[0-9]+") or raise
    return [int(found.as_str()) or raise for found in number.find_iter(text)]
```

Nobody writes down what a crate offers: the compiler reads it from the crate, in the version that the project
uses. A file outside of a project gets the newest version.

| In Rust | Here |
|---|---|
| `Regex::new(text)` | `Regex(text)` |
| `Type::function(x)` | `Type.function(x)` |
| `value.method(x)` | `value.method(x)` |
| `Result<T, E>` | gives a `T` and may raise an `E`, so it needs `or raise` or `or stop` |
| `Option<T>` | `T \| None` |
| an iterator | something for `for`, for a comprehension or for `list(...)` |
| `usize`, `u8`, `i32` and the like | `int`; one that does not fit stops the program and names the line |
| `&str`, `String` | `str` |
| `&[T]`, `Vec<T>` | `list[T]` |

- `from rust.regex.bytes import Regex as BytesRegex` goes into a module of the crate, and gives another name.
- An error of a crate that goes to the caller needs a name here, as `RegexError` has above.
- `==`, `<` and `print` work with a value of a crate when Rust can compare it, put it in order or write it.
- What counts places in a text, such as `found.start()`, counts bytes in Rust, and `len(text)` counts characters.

### What Rust brings along

`rust.std` is there without a crate, and needs no line in `Cargo.toml`:

```python
from rust.std.fs import File
from rust.std.io import BufReader, BufWriter, Write
from rust.std.time import Instant


def copied(source: str, target: str) -> float raises IoError:
    begin = Instant.now()
    out = BufWriter(File.create(target) or raise)
    for line in BufReader(File.open(source) or raise).lines() or raise:
        out.write_all(line.encode()) or raise
        out.write_all(b"\n") or raise
    out.flush() or raise
    return begin.elapsed().as_secs_f64()
```

- `with (File.create(path) or raise) as file:` closes whatever cannot be copied: a file, a connection, a lock. Behind the
  lines its name means nothing any more.
- [`open`](#files) gives a `BufReader[File]` to read and a `BufWriter[File]` to write, so that a function may take one as
  `mutable file: BufWriter[File]`.
- The fields that a crate leaves open can be read, as `output.stdout` of a `Command`. They cannot be changed from here.
- The methods of a trait, such as `write_all` of `Write`, are there without a line that imports the trait.
- Each item of an iterator may be an error, as a line of a file may. `or raise` behind the iterator is for all of them.
- A path is a `str` or a `PathBuf`. `std::io::Error` is called `IoError`, as everywhere in the language.
- A type that leaves types open says in brackets what it is made for: `HashMap[str, int]`.

### Values that change

A method that changes its value, such as `out.write_all(...)`, needs a variable of your own or a `mutable` parameter, as
`append` does. Two names for one value are one value here, too, and `clone(x)` makes a second one.

Some methods give a part of the value, or the value itself, to go on changing it. They are written one behind the other,
on the line that begins with the value:

```python
from rust.std.process import Command


def commit(message: str, files: list[str]) -> bool raises IoError:
    git = Command("git")
    git.arg("commit").arg("-m").arg(message)
    for file in files:
        git.arg(file)
    done = git.status() or raise
    return done.success()
```

What `git.arg(file)` gives has no name of its own: `git` is the name. `Command("git").arg("status").status() or raise` needs
none, because the line also ends it.

Some values cannot be copied, such as a `File`. When one is given away, as the file above goes into the `BufWriter`, its
name cannot be used later. A function gets such a value by `take file: File`, and can give one back.

### Values that look into others

A `Match` is a place in the text that was searched. It stays in the block where
it was found, and cannot be kept in a list or given back. What you need of it can: `found.as_str()` is a text of its
own. The text it looks into needs a name, and that name keeps its value until the `Match` is no longer needed.

### Types that a call chooses

Some functions give whatever type is asked for. The brackets say it, or the type of the variable:

```python
from rust.rusqlite import Connection, Error as SqlError
from rust.rusqlite.types import FromSql


implement Connection:
    def scalar[T: FromSql](self, sql: str) -> T raises SqlError:
        return self.query_row(sql, (), lambda row: row.get(0) or raise) or raise


def people(db: Connection) -> int raises SqlError:
    return db.scalar[int]("SELECT COUNT(*) FROM people") or raise
```

`[T: FromSql]` leaves the type open to all that have the trait of the crate. A `lambda` is given where Rust takes a
function. When that may fail, as `row.get(0)` may, `or raise` in it is an error for the crate, which passes it on.

### How much of a crate

Of 15 crates that many programs use, a call was written for each public function, and given to the compiler. What it
lets through was given to rustc, which refused none:

| Crate | Public | Can be called | | Crate | Public | Can be called |
|---|---|---|---|---|---|---|
| `semver` | 13 | 100% | | `uuid` | 103 | 55% |
| `regex` | 141 | 92% | | `tokio` | 791 | 54% |
| `walkdir` | 27 | 78% | | `serde_json` | 112 | 51% |
| `chrono` | 345 | 76% | | `rand` | 28 | 43% |
| `csv` | 130 | 75% | | `rayon` | 22 | 32% |
| `clap` | 489 | 68% | | `itertools` | 80 | 24% |
| `url` | 58 | 67% | | `ndarray` | 300 | 7% |
| `reqwest` | 139 | 62% | | | | |

All together that is 1,576 of 2,778, or 57%. Methods of traits and macros are not counted. The most frequent reasons for
the others:

- They ask for more of a type than the language can say, as nearly all of `ndarray` does.
- They belong to one form of a type only, such as `Array<f64, Ix2>`.
- They are `async`, or keep a function for later.
- Their crate says that they are outdated.

Such a one is refused with its reason. Call it in a function with `rust:`:

```python
def loud(pattern: Regex, text: str) -> str:
    rust:
        pattern.replace_all(text, |found: &regex::Captures| found[0].to_uppercase()).into_owned()
```

## In a Cargo project

`carnelian new shop` starts a runnable project, and `carnelian new shop --lib` starts a Rust library. To add
Carnelian to an existing Cargo project, put `.crn` files beside the `.rs` files and wire up `Cargo.toml`,
`build.rs`, and `lib.rs` (a module can move over one at a time):

```toml
[dependencies]
# Dict and Set that keep insertion order, plus optional stdlib crates.
carnelian-std = { git = "https://github.com/Kohaku-Lab/Carnelian" }

[build-dependencies]
carnelian = { git = "https://github.com/Kohaku-Lab/Carnelian" }
```

```rust
// build.rs
fn main() {
    carnelian::build("src");
}
```

```rust
// lib.rs: a `pub mod` for each `.crn` file in the folder
include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));
```

`src/rank.crn` is then `crate::rank`, as `src/rank.rs` was. A folder below has a line of its own in its
`mod.rs`, with its path: `"/text/carnelian.rs"`. Neither crate is on crates.io yet.

Some standard library modules need features of `carnelian-std`. For instance, `carnelian_std::random::os_random`
in a `rust:` block needs `features = ["random"]` on the same dependency. `carnelian run` and Python imports add
what they need themselves. In a Cargo project `build` and `eject` tell you the line to add when cargo can show
that the dependency is missing. `eject` leaves it in place.

Rust uses dicts and sets like a `HashMap` and a `HashSet`. With the feature `indexmap` they turn into those of that crate, and back:
`IndexMap::from(dict)`.

- A class whose fields all have a default has `Default` in Rust, too.
- A function that a parameter is, such as `wanted: (User) -> bool`, is an `impl Fn(&User) -> bool` where it is only called.
  In a method of a trait, and where it is passed on, it is a `&dyn Fn(&User) -> bool`.

### Types from the Rust beside it

`rust.crate` is the project itself, so a file takes from an `.rs` file what stands there, by the path that Rust uses:

```python
from rust.crate.log import Log
from rust.crate.model import Order, OrderNo, Payment, Stage, reduced


def pay(mutable order: Order, payment: Payment, mutable log: Log):
    assert order.stage == Stage.Open, "this order is paid"
    order.payment = payment
    order.go_to(Stage.Paid)
    log.add(f"{order.no} is paid")
```

- A struct or an enum that holds only what the language knows is used like one of another `.crn` file: `Line("pen", 2, 100)`
  makes one from its fields, the fields can be read and changed, and `match` names each variant that is missing. The parts of
  `Split(i64, i64)` have no names, so they are given in their order. All of its fields must be open to the crate, and it needs
  `Clone`, `Debug` and `PartialEq`, as every class has them.
- Any other type is used like one of a crate, by its functions and methods.
- What is `pub(crate)` can be taken, too. What is private cannot.
- The Rust of the project may use the types of the `.crn` files at the same time. A trait that Rust implements stands in a
  `.crn` file that takes nothing from `rust.crate`.
- Only the project can build such a file. `carnelian run` and an import in Python refuse it.

What is wrong with a program ends the build with the message of `carnelian check`. An error that rustc finds in a
`rust:` body names a line of the Rust that was made; `carnelian cargo check`, and every other command of cargo
behind `carnelian cargo`, names the line of the `.crn` file.

### Leaving again

`carnelian eject` lets a project go on without Carnelian. Each `.crn` file gets its Rust beside it as an `.rs` file,
with its comments and formatted by rustfmt; `include!` becomes `pub mod`; `build.rs` and `Cargo.toml` lose what they
said about Carnelian. What stops the program then names a line of the Rust. The `.crn` files stay, and nothing
uses them. When something is wrong, nothing is changed.

## For Python

`export User, top_names to python` lets Python use these functions, classes, enums and errors. The line stands at the top of a
file, below what that takes from others, and there may be several. It changes nothing for Rust, which can use everything that is
public, and nothing in the file runs in Python: Python calls the Rust that it becomes.

```python
export User, top_names to python


class User:
    name: str
    score: float
    tags: list[str] = []


def top_names(users: list[User], limit: int = 10) -> list[str]:
    ...
```

`carnelian new shop --python` creates the full Rust + Python package layout with `pyproject.toml`, `pyo3`, and
`_rs.pyi` ready for `maturin develop`. In an existing crate, `carnelian build` generates a `python` submodule
behind a `python` Cargo feature; register it in your `#[pyo3::pymodule]` with `users::python::add_to(module)`.

While you write, there is a shorter way. After these two lines `import shop` finds `shop.crn`, as it finds `shop.py`:

```py
import carnelian

carnelian.allow_imports()
```

- A file is compiled when it is imported for the first time, and again when it or one that it uses changed. The first time
  takes longest, because the crates are built too. What Python has loaded stays until it starts again.
- Files that take names from each other are compiled together, so a class is the same in all of them. They are looked for in the
  package, or beside the file when it is in none.
- A mistake in the program is an `ImportError` with the message that `carnelian check` gives.
- Crates come in the version of the `Cargo.toml` above the file, and else in the newest one.

It needs cargo. For others, make a wheel: with maturin, `features = ["python"]` in `[tool.maturin]` makes the wheel. `tests/projects/rust_python/` is a
whole package that is built this way.

- `carnelian stubs users.crn -o _rs.pyi` writes what editors and type checkers read.
- Other threads of Python [run meanwhile](#other-threads) where a function takes long.
- Defaults and named arguments work as in the language. Classes have `==`, `repr` and `copy.copy`.
- An error becomes an exception with the same fields, and the first one is its `__cause__`. `ParseError` is
  a `ValueError` and `IoError` an `OSError`. `or stop`, and everything else that stops a program, is a
  `RuntimeError`.
- `mutable` changes the object, list or dict of Python. Objects inside a list or a dict cannot be changed that
  way; the compiler says so.
- `__init__` says what Python gives to make an object, and `__add__`, `__len__`, `__enter__` and the others are there under
  their own names.
- A generic function or class, a function that takes a function, `any X`, and a class that is a kind of another are
  not for Python so far. A trait of the same file is no hindrance: its methods go over with the class.
- Every class that Python meets has to be in such a line, too, and so does every enum and every error. The compiler writes the
  line that is missing.
- An enum becomes a class with one below it for each kind. `Shape.Circle(2)` makes one, `Shape.Empty` is one, and
  `case Shape.Circle(r):` works in the `match` of Python. They never change, so there is nothing to copy, and a
  method that changes one is not for Python.
- A `set` is a set, a `tuple` a tuple and `bytes` are bytes. A `u8` is an int that has to fit.
- What another file of the program exports is the same class everywhere. `add_to` of each file is called.

An object lives in Rust, and Python holds it. Two things follow from that, and both are unlike Python:

- What an object holds comes out as a copy: `user.tags`, or `team.lead`. The same goes for what a function
  gives back of its arguments. Changing such a copy would be lost, so it is a `TypeError` that says what to
  do instead: `user.tags = [*user.tags, "new"]`.
- What goes in is copied too. After `team = Team(ann)`, a change of `ann` is not seen in `team`.

For the same reason a call that changes a list or an object does not take it a second time in another
argument; that is a `ValueError`.

### Other threads

Python lets one thread run at a time, and whoever runs holds its lock, the GIL. A function gives the lock back while it runs
when both are true:

- It takes long: there is a loop in it, a comprehension, a sort or a call into a crate, it reads or writes a file, or it
  calls a function that does.
- What it takes are values: numbers, texts, lists, dicts. An object of Python stays with the thread that holds the lock.

A method keeps the lock, because it has its object. The line can say it otherwise:

```python
export Index to python(release_gil=True)
export total to python(release_gil=False)


class Index:
    words: list[str]

    def count(self, word: str) -> int:
        return len([one for one in self.words if one == word])


def total(numbers: list[int]) -> int:
    return sum(numbers)
```

With `release_gil=True` another thread may use the same object meanwhile. While one of them changes it, the other one gets a
`RuntimeError`, and nothing is ever half changed.
