# Names, types and numbers

## Identity

`a is b` asks whether both refer to the same object. It never calls `__eq__`. `is not` gives the opposite answer.
Class instances, lists, dicts, sets and iterators have identity. A subclass and its parent can name the same object.

```python
a = [1]
b = a
print(a is b, a is [1], a is clone(a))  # True False False
```

`clone` gives a new list. An iterator cannot be cloned.
In `a is b is not None`, the middle expression runs once and the second comparison runs only if the first holds.
Two absent values compare identical; an absent and a present value never do. `x is None` works for any optional type.

Numbers, bools, text, bytes, tuples, enums and errors are values. Compare their contents instead.
Functions have no identity, even when stored under a name. You can still ask `callback is None`. An open type `T` or a
crate type does not guarantee identity. A `view` parameter borrows contents only, but a shared object in a borrowed list
has its own identity. For an item stored as `own`, a name still denotes its [place](sharing.md); moving that item can stop
an operation before the comparison.

## Names and types

A name keeps its type. `cups = 3` infers `int`; `price: float = 3` converts the integer to `3.0`.
Inside a function, the first use that tells what `[]`, `{}` or `set()` holds gives it its type.

```python
orders = []
orders.append("tea")  # orders is a list[str]
```

A dictionary can get its key and value types from different lines. `None` beside an `int` makes
`int | None`, in a list, a set or either part of a dictionary. `[None, 3]` and `[3, None]` both
give `list[int | None]`. `slots = [None] * n` gets the same type from `slots[0] = 3` later.
If nothing fills in the type, write it yourself: `slots: list[int | None] = [None] * n`.

Where `T` fits `U`, `T | None` fits `U | None`. For example, an `int | None` can go in a
`float | None` field. Only a present value is converted. A whole `list[int | None]` cannot stand
for a writable `list[float | None]`: the second list could receive a fraction.

Each tuple position has its own type. `(1, None)` gives `tuple[int, None]` and also fits
`pair: tuple[int, str | None] = (1, None)`.

`text.upper()` returns new text. Write `text = text.upper()` to keep it. A line like `sorted(xs)` that
makes a value and does nothing with it is an error. Use `xs.sort()` to change the list or `_ = sorted(xs)`
to discard the result on purpose.

| Type | Example |
|---|---|
| `int`, `bigint`, `float`, `bool` | `42`, `bigint(2) ** 200`, `3.5`, `True` |
| `str`, `bytes` | `"tea"`, `b"tea"` |
| `list[int]`, `tuple[str, int]` | `[2, 3]`, `("tea", 2)` |
| `dict[str, int]`, `set[str]` | `{"tea": 2}`, `{"tea", "milk"}` |
| `int \| None` | a number, or no value |
| `int \| str` | either a number or text |

### Names of the whole file

```python
MINUTES = 60
SECONDS_PER_HOUR = MINUTES * 60
VOWELS = {"a", "e", "i", "o", "u"}

type Row = list[float]
```

Values at file scope are constants. Unlike Python, Carnelian evaluates `WORDS = Regex(r"\w+")` the
first time `WORDS` is used, not when the file is imported. Every use shares that same value. To change
a copy, write `letters = clone(VOWELS)`. A constant cannot depend on itself, even through a function.
Use `or stop` for a call that can fail.

`type Row` gives `list[float]` a shorter name. To keep two kinds of numbers separate, use
[a distinct type](abstractions.md#distinct-types).

## Numbers

`int` is a signed 64-bit integer. You can write `1_000`, `0xff`, `0o17` or `0b101`.

| Expression | Result |
|---|---|
| `7 / 2` | `3.5` |
| `-7 // 2`, `-7 % 2` | `-4`, `1` |
| `divmod(7, 2)` | `(3, 1)` |
| `2 ** 3`, `pow(2, 3)` | `8` |
| `int(1.9)`, `round(1.9)`, `float(2)` | `1`, `2`, `2.0` |

For integers of any size, start with a `bigint`: `n = bigint(2) ** 200`. `bigint(2 ** 200)` is too late:
`2 ** 200` overflows before the conversion. A large literal can also have a type: `n: bigint = 12345678901234567890`.
`bigint(text) or raise` reads a decimal integer or raises `ParseError`.

An `int` can stand where a `bigint` is expected. `n + 1` stays a `bigint`; `n + 0.5` and `n / 2` give floats.
Comparisons with floats do not round the integer first. Use `int(n)` to go back to 64 bits, including for an index,
shift count or integer exponent. A result that does not fit, a negative integer exponent or division by zero stops the program.

## None

`int | None` means a number or no value. Check for `None` when zero should count as a real value.

```python
def display(count: int | None) -> str:
    if count is None:
        return "unknown"
    return str(count)
```

`display(0)` returns `"0"`. By contrast, `count or 10` uses `10` for both `None` and zero.
`isinstance(count, int)` also accepts zero.

The compiler follows `if`, early returns, `while`, `and`, `or` and comprehension filters. A check on a field like
`node.next` holds until something can change it or its owner. A field can refer to another object of the same type:

```python
class Node:
    value: int
    next: Node | None = None

    def total(self) -> int:
        result = self.value
        node = self.next
        while node is not None:
            result += node.value
            node = node.next
        return result
```

## Bytes, bits and small numbers

`data = b"\x00a"` contains two bytes. `data[1]` is the integer `97`; `data[1:]` is `b"a"`.
`bytes([1, 2])` builds bytes from integers. `text.encode()` and `data.decode() or raise` convert UTF-8;
invalid input raises `ParseError`. `data.hex()` writes hexadecimal digits. `ord` accepts a single byte too.

Use `&`, `|`, `^`, `<<` and `>>` on integers: `flags & 0b100` selects one bit.
A sized number specifies storage: `u8`, `u16`, `u32`, `u64`, `usize`, `i8`, `i16`, `i32` or `f32`.
Calculations use `int` or `float`. `sizes.append(u8(n))` checks the range before storing the result.

---

[The language: all pages](README.md)
