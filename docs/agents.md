# Carnelian for AI agents

You know Python and Rust. This page is what you would get wrong. Read it once, write the program, then let the compiler check it.

**What this page does not name works as in Python. Use it, and do not write around it.** A doubt costs one `check`, and a helper of your own
costs the reader for ever.

**The language in four lines.** Carnelian is statically typed, looks like Python, and compiles to Rust. Names share objects, as in
Python: `b = a` is one list with two names, and there is no borrow checker to satisfy. A first line says everything a caller must know:
types, what is changed (`mutable`), and how it fails (`raise`). What the compiler cannot prove right is refused, with the repair.

## Work like this

```sh
carnelian check shop.crn          # types, errors, missing cases; fast, no Rust is compiled
carnelian run shop.crn -- a b     # build and run `def main():`, with arguments
carnelian run --release shop.crn  # the same, optimized
carnelian explain shop.crn        # every copy the program makes, why, and which are in a loop
carnelian format shop.crn         # lay the file out
```

1. Write the whole file. Run `check`. It reports all mistakes at once, each with a line that starts with `=`: **that line is the fix**.
   Where it offers several, they mean different things. Choose by what the program should do.
2. Run it and compare the output with what you expect.
3. If speed matters, run `explain` and remove the copies that are in a loop. See [Speed](#speed-only-where-it-matters).

If you cannot tell why something fails, see [Is it you, or Carnelian?](#is-it-you-or-carnelian)

## One program with most of it

```python
"""Counts what was sold, from lines such as `tea,3,2.50`."""

from std.env import args
from std.io import eprint


class BadLine(Exception):
    number: int
    text: str

    def __str__(self) -> str:
        return f"line {self.number}: cannot read {self.text!r}"


class Sale:
    item: str
    count: int
    price: float = 0.0

    def total(self) -> float:
        return self.count * self.price


class Report:
    sales: list[Sale] = []
    by_item: dict[str, float] = {}

    def add(mutable self, sale: Sale):
        self.sales.append(sale)
        self.by_item[sale.item] = self.by_item.get(sale.item, 0.0) + sale.total()

    def best(self) -> tuple[str, float] | None:
        if not self.by_item:
            return None
        return max(self.by_item.items(), key=lambda entry: entry[1])


def parse_sale(number: int, line: str) -> Sale raise BadLine:
    parts = [part.strip() for part in line.split(",")]
    if len(parts) != 3:
        raise BadLine(number, line)
    try:
        return Sale(parts[0], int(parts[1]), float(parts[2]))
    except ParseError as error:
        raise BadLine(number, line) from error


def load(text: str) -> Report raise BadLine:
    report = Report()
    for number, line in enumerate(text.splitlines(), start=1):
        if line.strip():
            report.add(parse_sale(number, line) or raise)
    return report


def main() raise IoError:
    paths = args()
    text = (read_text(paths[0]) or raise) if paths else "tea,3,2.50\nmilk,1,1.20\ntea,1,2.50\n"
    try:
        report = load(text)
    except BadLine as error:
        eprint(str(error))
        return
    for item, amount in sorted(report.by_item.items(), key=lambda entry: (-entry[1], entry[0])):
        print(f"{item:<8}{amount:>8.2f}")
    best = report.best()
    if best is not None:
        print("best:", best[0])
```

Notice: fields make the constructor; defaults such as `[]` are new for each object; `mutable self` because `add` changes the object;
every call that can fail is followed by `or raise` or stands in a `try`; `best` is checked for `None` before it is used.

## As in Python

All of this is there and does what you expect, so there is no reason to avoid it:

```python
class Rule:
    name: str
    test: (str) -> bool
    hits: int = 0


class Rules:
    by_name: dict[str, Rule] = {}

    def add(mutable self, rule: Rule):
        self.by_name[rule.name] = rule

    def fire(mutable self, text: str) -> list[str]:
        fired = [rule for rule in self.by_name.values() if rule.test(text)]
        for rule in fired:
            rule.hits += 1
        return sorted(rule.name for rule in fired)


def main():
    rules = Rules()
    rules.add(Rule("short", lambda text: 1 <= len(text) <= 3))
    rules.add(Rule("x", lambda text: text.startswith("x")))
    print(rules.fire("xy"), rules.by_name["x"].hits)

    ages = {"ann": 30, "bo": 25, "cy": 41}
    del ages["bo"]
    gone = ages.pop("dee", None)
    print(gone is None, "ann" in ages, [name for name, age in sorted(ages.items()) if age > 30])
    name, _, rest = "key = a = b".partition("=")
    print(name.strip(" \t"), rest.split("=", 1), "-" * 5, rest[::-1].strip())
    low, *others = [3, 1, 2]
    low, others[0] = others[0], low
    print(low, others, others[1:], [*others, 9], {**ages, "zed": 1}, not others)
    print(f"{255:08x} {round(2.675, 1)} {int('ff', 16) fallback 0}", "a-b-c".replace("-", "+", 1))
```

That is slices and negative indexes, `*` on texts and lists, `del`, unpacking everywhere, `a = b = 0`, `f(*pair)`, swapping, comparisons in
a row, comprehensions, `:=`, `continue` and `break`, `yield from`, `@property` that only reads, `a | b`, `Kind.Int(_) | Kind.Plus` and `Point(x=0, y=y)` in a `case`, `groups.setdefault(key, Stats()).add(3)`, `adj.setdefault(u, {})[v] = 1`, texts of several lines in `"""` also as `f"""` and `t"""`,
texts side by side that make one, `float(n)`, `chr` and `ord`, `set()` as a default of a field,
`//` and `%` that round down, tests such as `n is not None and n > 3`, all the formats of an f-string, fields that hold functions, classes
without fields, and the methods of `str`, `list`, `dict` and `set`. The few that are missing stand in the table that follows.

## From Python: what to write instead

| You would write | Write |
|---|---|
| `import json`, `import sys`, `from typing import ...`, `@dataclass`, `if __name__ == "__main__":` | none of them. `from std.json import parse_json`; `class` already is a dataclass; `def main():` is the start |
| `def f(x):` | `def f(x: int):`. Every parameter has a type |
| `Optional[int]`, `Union[int, str]`, `Callable[[int], str]` | `int \| None`, `int \| str`, `(int) -> str`. One that changes what it gets: `(mutable Result) -> None` |
| `class Color(Enum): RED = 1` | `enum Color:` with one name per line; a variant can hold data |
| `class Shape(ABC)`, `Protocol` | `trait Shape:`, and `any Shape` where you take one |
| `except KeyError`, `except ZeroDivisionError`, or `except IndexError` around `xs[i]` | test first: `d.get(key)`, `if key in d`, `if i < len(xs)`. These mistakes **stop** the program, and nothing catches them |
| `try: n = int(text)`, `except ValueError: n = 0` | the same, or in one line: `n = int(text) fallback 0` |
| `-> Iterator[int]` on a generator | `-> yield int` |
| `with open(path) as f:` | `with (open(path) or raise) as f:`, with the parentheses |
| `xs.sort()` on a parameter | `mutable xs: list[int]`, or `own = sorted(xs)` to leave the caller's alone |
| `x = "3"`, then `x = int(x)` | a second name. A name keeps its type |
| `defaultdict(list)` | `d.setdefault(key, []).append(x)` |
| `defaultdict(int)`, `Counter` | `d[key] = d.get(key, 0) + 1`, or `Counter` from `std.collections` |
| `nonlocal n`, `global N` | return the value, or keep it in an object. An inner function may change a list or an object, but give no name outside a new value |
| `tuple(xs)` | keep a list. The length of a tuple is part of its type |
| `"%d" % n`, `"{}".format(n)` | `f"{n}"` |
| `print(x, file=sys.stderr)`, `sys.stdin.read()`, `sys.exit(2)` | `eprint(x)`, `read_stdin() or raise` from `std.io`; `exit_now(2)` from `std.env` |

Also different:

- A line that makes a value and drops it is an error when nothing else happens there: `sorted(xs)`. Write `_ = ...` if you mean it.
- `int` has 64 bits and **stops on overflow**. Use `bigint(1)` for larger numbers (or `int = "bigint"` under
  `[package.metadata.carnelian]` in the `Cargo.toml` of a project), and mask as you go: `h = (h * 33 + b) & 0xffffffff`.
- A `float` cannot be a dict key or a set item. A class can, once it has `__hash__`. Tuples, texts, integers and enums can.
- `a is b` asks whether two names hold the same object. It is for shared objects, lists, dicts and sets. For numbers, texts and functions it is
  refused: use `==`. `x is None` is for what may be `None`.
- To order objects, give a `key=`, or define `__lt__`. `T | None` has no order.
- A dict or a set that gets or loses entries while you loop over it stops the program. Loop over `list(d)`.
- A set keeps the order in which its items came.
- Values at the top of the file are constants. They are made on first use and never change.
- Type an empty collection when its first use does not tell: `found: dict[str, list[int]] = {}`. Mixed items need it, too:
  `xs: list[int | str] = [1, "a"]`.
- Tuples hold at most eight values. There are no packages of Python, and no `eval`, `for ... else`, multiple inheritance or `*` import.

## From Rust: what to write instead

| You would write | Write |
|---|---|
| `let mut x = 1` | `x = 1`. Every local name can change |
| `&T`, `&mut T`, `T` as a parameter | `x: T` shares. `mutable x: T` lets the caller see changes. Lifetimes do not exist |
| `Result<T, E>` | `-> T raise E` |
| `expr?`, `.map_err(\|_\| E::Bad)?` | `expr or raise`, `expr or raise Bad("...")` |
| `.unwrap()` of a `Result`, of an `Option` | `expr or stop`; `assert x is not None` |
| `anyhow::Result<T>`, `Box<dyn Error>` | `-> T raise` |
| `Ok(x)`, `Err(e)` | `return x`, `raise e` |
| `Option<T>`, `Some(x)`, `None` | `T \| None`, `x`, `None` |
| `if let Some(x) = f()` | `x = f()`, then `if x is not None:`. In the block `x` is a `T` |
| `.unwrap_or(0)` of a `Result`, of an `Option` | `expr fallback 0`; `x if x is not None else 0`. `x or 0` also replaces zero and empty texts |
| `a / b` of integers that rounds toward zero | `trunc_div(a, b)` from `std.math` |
| `match x { A::B(n) => ... }` | `match x:` and `case A.B(n):`. Every alternative must be there |
| `Vec`, `HashMap`, `HashSet`, `String`, `&str` | `list`, `dict`, `set` (both keep their order), `str` |
| `impl Trait for T`, `dyn Trait`, `T: Trait` | `class T(Trait):` or `implement Trait for T:`, `any Trait`, `[T: Trait]` |
| `Rc<RefCell<T>>`, `.clone()` of it | just the object. `b = a` gives it a second name |
| `x.clone()` of a value | `clone(x)`, a deep copy |
| `Regex::new(r)` of a crate | `Regex(r) or raise` after `from rust.regex import Regex` |

## Errors

- **The first line says whether a function can fail.** `raise` alone means any error. `raise A, B` tells the caller which ones, and then those
  are all it may raise. Without either, the function handles everything itself.
- `ValueError`, `TypeError`, `RuntimeError` and `IndexError` can be raised and caught as they are. `int(text)` and `float(text)` raise
  `ParseError`, which is a `ValueError`; files raise `IoError`. These names are built in.
- **After a call that can fail, say what happens then.** One of these covers the whole expression before it, as in `int(a) + int(b) or raise`:

| Write | When the call fails |
|---|---|
| `call() or raise` | the error goes to the caller |
| `call() or raise Mine("...")` | your error goes to the caller, with the first one as its cause |
| `call() fallback 0` | this value is used instead |
| `call() or stop` | the program ends and names the line |

- These four deal with errors and with nothing else. **`None` is no error**: for `d.get(key)`, write `if x is None:` and decide there.
  A plain `or` is Python's and tests truth.
- In a `try`, write the call alone. The `except` clauses must cover **every** error it can raise; the others need an `or raise` and
  a place in the first line. `except (A, B) as error:` takes two.
  Around a function that says `raise` alone, end with `except Exception:`, as anything can come.
- `error` in `except ... as error` is the error itself: print it, use its fields, `raise error` again, or ask `isinstance(error, A)`.
- An error class without fields takes a message, which is its `message`. One with fields takes their values, and may have a `__str__`. A child with fields of a
  parent without any takes both, the message first: `NoFunds("Ann is short", 2)`.
- A parent covers its children: `class AppError(Exception)`, `class NotFound(AppError)`, then `raise AppError`.
- In a comprehension, put it where the call is, `[int(x) or raise for x in parts]`, or after the whole of it.
- A mistake of the program is a stop, not an error: a missing key or item, division by zero, overflow, a failed `assert`.

## Who owns what

Start with plain types. They behave as in Python and are right. Three words change that:

| Word | Meaning | Use it when |
|---|---|---|
| `mutable x: T` | the caller sees the changes | the function changes `x`. Needed for `self`, too |
| `x: view T` | lent for the call, cannot be kept | a loop over many objects or numbers is slow, or a crate wants `&T` |
| `x: own T` | handed over, gone for the caller | the function keeps a text (`own str`), or you want it promised that nobody else has it |

None of them is needed to call a crate: what it takes away is handed over by itself when nobody uses it afterwards.

They go in signatures and fields, never before a local name. What you give to a `mutable` parameter needs a name of its own:
`fill([1])` is refused, as nobody would see the change. `str`, numbers, tuples and enums take no `view`.
`check` tells you when one is needed, and where.

```python
class Player:
    name: str
    hp: int = 100


def heal(mutable players: list[Player], amount: int):
    for player in players:
        player.hp = min(player.hp + amount, 100)


def weakest(players: list[Player]) -> Player:
    return min(players, key=lambda player: player.hp)


def main():
    team = [Player("Ann", 40), Player("Bo", 70)]
    first = weakest(team)
    first.hp += 5
    heal(team, 10)
    print(team[0].hp, first.hp)  # 55 55: one object
    backup = clone(team)  # the players in it, too
    team[0].hp = 0
    print(backup[0].hp)  # 55
```

## None, enums and match

After `if x is None: return`, `x` has a value. The check holds for fields too, until something could change them. If the compiler
loses it, give the value a name first: `left = node.left`, then test `left`.

```python
enum Token:
    Number(value: float)
    Symbol(name: str)
    End


enum Expr:
    Num(value: float)
    Binary(op: str, left: Expr, right: Expr)


class DivideByZero(Exception):
    pass


def evaluate(expr: Expr) -> float raise DivideByZero:
    match expr:
        case Expr.Num(value):
            return value
        case Expr.Binary("/", left, right):
            below = evaluate(right) or raise
            if below == 0.0:
                raise DivideByZero("division by zero")
            return (evaluate(left) or raise) / below
        case Expr.Binary(op, left, right):
            a = evaluate(left) or raise
            b = evaluate(right) or raise
            return match op:
                case "+": a + b
                case "-": a - b
                case _: a * b


def describe(token: Token) -> str:
    return match token:
        case Token.Number(value): f"number {value}"
        case Token.Symbol(name) if name == "": "nothing"
        case Token.Symbol(name): name
        case Token.End: "end"


def main():
    print(describe(Token.End), describe(Token.Number(2)))
    print(evaluate(Expr.Binary("/", Expr.Num(1), Expr.Num(4))) or stop)
```

Enum values never change, may contain their own kind without a `Box`, and compare by content. A variant without data has no
parentheses: `Token.End`. A guard does not cover a case. Prefer an enum to a text that says which kind something is.

## Functions, generics and traits

```python
trait Shape:
    def area(self) -> float

    def about(self) -> str:
        return f"area {self.area():.1f}"


class Square(Shape):
    side: float

    def area(self) -> float:
        return self.side * self.side


class Circle(Shape):
    radius: float

    def area(self) -> float:
        return 3.14159 * self.radius**2


def total(shapes: list[any Shape]) -> float:
    return sum(shape.area() for shape in shapes)


def first_where[T](items: list[T], test: (T) -> bool) -> T | None:
    for item in items:
        if test(item):
            return item
    return None


class Stack[T]:
    items: list[T] = []

    def push(mutable self, item: T):
        self.items.append(item)

    def pop(mutable self) -> T | None:
        return self.items.pop() if self.items else None


def evens(limit: int) -> yield int:
    for n in range(0, limit, 2):
        yield n


def main():
    shapes: list[any Shape] = [Square(2.0), Circle(1.0)]
    print(f"{total(shapes):.2f}", shapes[0].about())
    print(first_where([3, 8, 9], lambda n: n % 2 == 0))
    stack = Stack[int]()
    stack.push(1)
    print(stack.pop(), stack.pop(), list(evens(7)))
```

- Bounds: `[T: Ordered]` to compare or sort, `[T: Key]` for a dict key, `[T: Equal]` for `==` and `in`, `[T: Shown]` to print.
  Join them with `and`.
- Inner functions see the names around them and can call themselves. They have no `[T]` of their own.
- A function that is stored, passed or returned has a type like `(int, str) -> bool`. If it can fail, `(str) -> int raise ParseError`.
  Where a function returns one and something raises, parentheses say who: `-> ((str) -> int raise ParseError)` is about the returned one,
  `-> ((str) -> int) raise ParseError` about the function itself.
- A parameter that is changed says so in a lambda, too: `lambda mutable result: result.tags.add("x")`.
- `key=`, `map` and `filter` take only functions that cannot fail.
- One parent class at most, and any number of traits. Override a method by defining it; `super().cost()` calls the one above.
- Operators are Python's: `__add__`, `__eq__`, `__lt__`, `__len__`, `__getitem__`, `__contains__`, `__iter__` (returns a list), `__enter__`,
  `__exit__(mutable self)`.

## Text

Every format of Python works, such as `{x:.2f}`, `{n:08x}`, `{n:,}`, `{share:.1%}`, `{name:>{width}}`, `{x!r}` and `{x=}`. `str` has Python's methods: `split`, `rsplit`, `partition`, `splitlines`, `strip`, `replace`, `find`, `join`, `isalnum`
and the rest. Indexes count characters, and `text[i]` walks from the start: loop with `for ch in text:`, or make `chars = list(text)`
once if you jump around, as a parser does.

## Standard library

Look here before you write a helper or add a crate. A `!` in this table marks a call that can fail. It is no syntax: write `read_text(path) or raise`.

| Module | Most used |
|---|---|
| built in | `read_text(path)!`, `write_text(path, text)!`, `open(path, "r" \| "w" \| "a")!`, `input(prompt)!`, `clone(x)` |
| `std.json` | `parse_json[User](text)!`, `to_json(value, indent=2)`, `read_json(path)!`, `write_json(path, value)!`; `parse(text)!` gives a `Json` enum: `Null`, `Bool(bool)`, `Int(int)`, `Float(float)`, `Text(str)`, `List(list[Json])`, `Object(dict[str, Json])`, to `match` or to ask: `.get("k")`, `.at(0)`, `.as_str()`, each `None` if it is not there; `JsonError` with `line`, `column`, `message` |
| `std.csv` | `parse_csv[Row](text)!`, `to_csv(rows)`, `parse_dicts(text)!`, `read_dicts(path)!`; `CsvError` |
| `std.env` | `args()` without the program name, `variable(name)`, `variable_or(name, default)`, `exit_now(code)` |
| `std.io` | `read_stdin()!`, `read_line()!` gives `str \| None`, `eprint(text)` |
| `std.cli` | `Parser(name)`: `.positional(name)`, `.option(name, short, help, default=None)`, `.flag(name, short, help)`, `.parse()!`; then `given.option("x")`, `given.option_int("n")!`, `given.flag("v")`, `given.positional("file")` |
| `std.fs`, `std.path` | `exists`, `is_dir`, `list_dir(path)!`, `list_tree(path)!`, `create_dir_all(path)!`, `remove_file(path)!`; `join`, `parent`, `name`, `stem`, `suffix` |
| `std.math` | `PI`, `inf`, `isfinite`, `sqrt`, `floor`, `ceil`, `round_to(x, digits)`, `gcd`, `hypot`, `sin`, `isclose`, `clamp` |
| `std.collections` | `Deque(items)`: `append`, `appendleft`, `pop`, `popleft`; `Counter(items)`: `most_common(n)`; `Heap[tuple[int, list[str]]]()`: `push(item)`, and `pop()` gives the smallest, or `None` when it is empty. Tuples and lists compare as in Python |
| `std.seq` | `grouped(items, key)`, `chunked(items, n)`, `windowed`, `unique`, `flatten`, `partition(items, test)`, `find`, `bisect_left`, `reduce(step, items, initial)` |
| `std.itertools` | `count`, `islice`, `chain`, `pairwise`, `accumulate`, `takewhile`, `product(a, b)`, `groupby`, `zip_longest` |
| `std.regex` | `is_match(pattern, text)`, `find(...)` gives `Match \| None` with `text`, `start`, `end`; `find_iter`, `replace_all`, `split` |
| `std.random` | `randint(1, 6)`, `choice(items)`, `shuffle(items)`, `Rng(42)` for the same values each time |
| `std.time`, `std.datetime` | `Instant()` and `.elapsed().total_seconds()`, `sleep(0.5)`; `Date(2026, 12, 31)`, `parse_date(text)!`, `today_utc()`, `TimeDelta(days=1)` |
| `std.http` | `get_json[User](url)!`, `get(url)!`, `post_json(url, value)!`, `download(url, path)!`; `HttpError` |
| `std.sqlite` | `db = connect(path)!` is a `Database`, also as a parameter: `db: Database`; `db.execute(t"insert into users values ({name})")!`, `db.rows[User](t"select ...")!`, or `db.rows[int](t"select count(*) ...")!` for one column; `execute` gives the number of changed rows; `SqliteError`. Foreign keys are on already, so no `PRAGMA`. No `BEGIN` or `COMMIT` either: `with (db.transaction() or raise):` commits at its end, and rolls back when an error leaves it |
| others | `std.hashlib`, `std.encoding.base64`, `std.decimal`, `std.statistics`, `std.process`, `std.logging`, `std.uuid`, `std.secrets`, `std.text`, `std.diff` |

Rust's own library is `from rust.std...`, such as `from rust.std.time import Instant`. Modules beside your file are
`from .shop import Item`, with the dot.

## Work side by side

`together:` runs its lines at the same time, one thread each. All of them may read the same list or object, and one line may change what no
other line uses. Each gives back numbers or texts.

```python
def is_prime(n: int) -> bool:
    return n > 1 and all(n % d != 0 for d in range(2, int(n**0.5) + 1))


def count_primes(start: int, end: int) -> int:
    return sum(1 for n in range(start, end) if is_prime(n))


def main():
    counts = [count_primes(start, start + 1000) together for start in range(0, 4000, 1000)]
    print(sum(counts))
```

For waits, use `async def`, `await`, and `await` on every line of a `together:` block. `async def main():` starts Tokio.

## Rust crates

```python
from rust.regex import Error as RegexError, Regex


def words(text: str) -> list[str] raise RegexError:
    pattern = Regex("[a-z]+") or raise
    return [found.as_str() for found in pattern.find_iter(text)]


def main():
    print(words("green tea, 2 cups") or stop)
```

`Type::new(x)` is `Type(x)`, `Type::f(x)` is `Type.f(x)`, and `E::A` is `E.A`. `Result` is an error to handle, `Option` is `T | None`,
and a turbofish is brackets: `from_str[Value](text)`. Import the trait as well when a method comes from one. Macros cannot be called;
`@derive(Serialize)` works. Keep a borrowed result only as long as you use it, and store `found.as_str()` instead of `found`. In a file
of its own a crate needs no setup. In a project, run `cargo add` first. About 70% of the functions of common crates can be called, so
look at the standard library first.

## When something is missing

A function can have its body in Rust. The first line stays Carnelian:

```python
def rises(xs: view list[int]) -> bool:
    rust:
        xs.windows(2).all(|pair| pair[0] <= pair[1])


def main():
    print(rises([1, 2, 2, 5]))
```

`int` is `i64`, `str` is `&str` as an input and `String` as a result, `view list[float]` is `&[f64]`, and `own list[str]` is
`Vec<String>`.

## Is it you, or Carnelian?

Carnelian is young, and it has mistakes of its own. Do not rewrite a program that is right, and do not blame the compiler for a rule.
What you see tells whose it is:

| What you see | Whose | What to do |
|---|---|---|
| `check` refuses a line and offers a repair | yours | do what the line with `=` says |
| `check` refuses something that reads well and has one clear meaning | nobody's: it is not there yet | write it in another way, and [tell us that you wanted it](#what-you-wanted-and-did-not-find) |
| `check` refuses what this page or the docs show | Carnelian's | report it, and go around it |
| a message says `this is a bug in Carnelian` | Carnelian's | the same |
| `check` is silent, and `run` says `the Rust of shop.crn does not compile` | Carnelian's, unless it is inside a `rust:` body of yours | the same. Changing types at random does not help |
| the program stops and names a line of yours | yours | a missing key or item, an overflow, a division by zero, an `or stop`, an `assert` |
| it runs and prints something wrong | unknown | go through the steps below |

When the output is wrong and nothing complains:

1. **Say what you expect, and why.** If the reason is a habit from Python, read the two lists under [From Python](#from-python-what-to-write-instead)
   first. Most surprises are there: what stops, what is shared, when a constant or a default is made.
2. **Ask Python.** Take the few lines that matter, with fixed input, and run the same in Python. If Python prints what Carnelian
   prints, the logic is yours.
3. **Run it without the shortcuts.** The compiler writes simple Rust first and then makes it nicer. `CARNELIAN_PLAIN=all carnelian run
   shop.crn` leaves the second part out. Both must print the same. **If they differ, it is a mistake of Carnelian, for certain.**
4. **Make it small.** Delete lines as long as it stays wrong. A mistake of yours usually shows itself at about ten lines. If ten lines are
   left that plainly mean one thing and do another, it is Carnelian's.
5. To see what it understood, read `carnelian steps shop.crn name` for one function, or the Rust from `carnelian build shop.crn`.

When it is Carnelian's:

- Write the line in another way that means the same: give a value a name of its own, use a plain loop for a comprehension, take away a
  `view` or an `own`. As a last way, use a body in Rust.
- **Tell the person you work for**, and say which line you changed because of it. Never leave out a check, an error or a case to make the
  compiler quiet.
- Report it with the smallest file, the whole output, and `carnelian --version`. A program that prints something wrong comes first.

### What you wanted and did not find

You write what seems natural to somebody who knows Python and Rust. Where that is refused, you have found something that others will
try, too. **That is worth a report even if the way around was easy**, and even if this page names the gap.

It counts when a reader would understand the line at once, and it can mean only one thing: a method or an argument of Python that is not
there, a form that works in one place and not in another, a message whose repair does not help. It does not count when a rule forbids it
on purpose, such as a hidden change of an argument, an error that nobody handles, or a name that changes its type.

Finish the work first. Then put a list at the end of your answer:

```text
Wanted in Carnelian:
- wrote:    doc["user"]["name"], where doc is a Json
  said:     an item is taken from a list, and this is Json
  used:     doc.get("user") and a test for None at each step
  why:      it is how JSON is read in Python, and in Rust with serde_json
```

The person decides whether it becomes an [issue](https://github.com/Kohaku-Lab/Carnelian/issues/new/choose). Do not open one on your own.

## For Python or for Rust

- For Python, put `export Item, restock to python` after the imports. Python writes `import carnelian`,
  `carnelian.allow_imports()`, then `import shop`. Export the classes in the signatures, too. Functions, classes and errors go across;
  generics, subclasses, iterators, `any` and `async` do not.
- For Rust, `carnelian new shop` makes a Cargo project. A `.crn` file in `src/` is a module like any other.

## Speed, only where it matters

1. `carnelian run --release`. A build without it is many times slower.
2. `carnelian explain` lists the copies. Most are texts. `own str` for a parameter that is stored, and integers instead of texts as keys,
   remove them.
3. In a hot loop over many objects or numbers, take `view list[Item]`. For a list that nobody else shares, `list[own Item]` keeps its
   items next to each other.

`view` and `own` change no result. Leave them out until you have measured.

## Before you hand it in

- [ ] Each parameter has a type, and a first line names all its errors.
- [ ] `mutable` stands on each parameter, and `self`, that the function changes, and on no other.
- [ ] Each call that can fail has `or raise`, `fallback`, `or stop`, or a `try` that covers all its errors. `or stop` only in `main`, in tests, or
      where it cannot happen.
- [ ] Input from outside never reaches `d[key]`, `xs[i]` or a division unchecked. Those stop the program.
- [ ] Kinds are enums, and a `match` has no `case _` that would hide a new one.
- [ ] What you wanted and could not write is listed under `Wanted in Carnelian:`, and so is each way around a mistake of Carnelian.
- [ ] `carnelian check` says nothing, `carnelian format --check` passes, and the output is what you expect.

More: [the language](language/README.md), [the standard library](library/README.md), [crates](rust/README.md),
[limits](start/limits.md).
