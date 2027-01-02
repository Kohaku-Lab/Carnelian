# Names, types and numbers

## Names and types

A name keeps its type. `cups = 3` infers `int`; `price: float = 3` converts the integer to `3.0`.
Inside a function, the first use that tells what `[]`, `{}` or `set()` holds gives it its type.

```python
orders = []
orders.append("tea")  # orders is a list[str]
```

`low = high = 0` gives both names the value. `a = b = [1]` makes one list with two names.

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

By default `int` is a signed 64-bit integer and `float` uses double precision. You can write `1_000`,
`0xff`, `0o17` or `0b101`.

To choose numeric defaults for a project, add this table to its `Cargo.toml`:

```toml
[package.metadata.carnelian]
int = "bigint"  # i64, i32 or bigint
float = "f32"   # f64 or f32
```

Carnelian starts at the source file and stops at the **first** `Cargo.toml` it finds going up, even if
there is no such table. Omitted keys keep the ordinary defaults. This works for the editor, Cargo,
`check`, `run`, `build`, `steps`, `explain`, `stubs` and Python's `allow_imports()`.

For one invocation, put `--int` or `--float` **before** the file name. Each overrides only its own key.
For example, `carnelian run --float f64 sample.crn` keeps the project's choice of integer. Options after
`sample.crn` go to the program. Nonstandard widths are reported on stderr, not mixed with program output.

Unqualified annotations, ordinary literals and local calculations use those widths. With `i32`, a result
outside its range stops at that operation, even if a later subtraction would fit. With `f32`, each
floating result rounds before the next operation: `(16777216.0 + 1.0) - 16777216.0` gives `0.0`.
`sum` checks each integer addition and rounds each single-precision addition, including when given a
starting value. A wider operand keeps its width through intermediate names, calls and containers.
A literal assigned directly to a specified width uses that width. Explicit `i64` and `f64` always mean
64 bits. Use explicit widths for an interface or data format that must not change with the project.
The standard library keeps its own widths; changing the defaults can change the Rust signature and
Python buffer format of an exported function.

With `int = "bigint"`, `int(n)` does not shrink a number. Choose `i64(n)` to bind a SQLite INTEGER or
`str(n)` to store decimal digits as TEXT. A Python list can hold `bigint` elements; a native numeric
buffer cannot.

| Expression | Result |
|---|---|
| `7 / 2` | `3.5` |
| `-7 // 2`, `-7 % 2` | `-4`, `1` |
| `divmod(7, 2)` | `(3, 1)` |
| `2 ** 3`, `pow(2, 3)` | `8` |
| `int(1.9)`, `round(1.9)`, `float(2)` | `1`, `2`, `2.0` |

With three integer arguments `pow(a, b, m)` gives the remainder of the power without building the whole
power. `pow(2, 3, -5)` is `-2`. A negative exponent uses the inverse: `pow(2, -1, 5)` is `3`. A zero
modulus or a negative exponent without an inverse stops the program.

`hex(-42)`, `bin(-42)` and `oct(-42)` give `"-0x2a"`, `"-0b101010"` and `"-0o52"`. The sign stands
before the prefix. These functions take an `int` or a `bigint`.

`int("-ff", 16) or stop` reads `-255`. A base from 2 to 36 accepts ASCII digits and letters. Use base 0 to
recognize `0b`, `0o` and `0x` or read decimal without leading zeros. A bad base, bad digits or a result
outside `int` raises `ParseError`.

With a second argument, `round` keeps the type of its input. `round(2.675, 2)` is `2.67`: the float is
just below the midpoint. An exact tie goes to the even choice, so `round(125, -1)` is `120`.
`round(3.5, 0)` gives `4.0`, while `round(3.5)` gives the integer `4`.

For integers of any size, start with a `bigint`: `n = bigint(2) ** 200`. `bigint(2 ** 200)` is too late:
`2 ** 200` overflows before the conversion. A large literal can also have a type: `n: bigint = 12345678901234567890`.
`bigint(text) or raise` reads a decimal integer or raises `ParseError`.

An `int` can stand where a `bigint` is expected. `n + 1` stays a `bigint`; `n + 0.5` and `n / 2` give floats.
Comparisons with floats do not round the integer first. With the ordinary defaults, use `int(n)` to go back to 64 bits, including for an index,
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

## The same object

`a is b` asks whether two names have the same object. `a == b` compares what is in them. `is` works for objects, lists,
dicts, sets and iterators, because several names can share one. Numbers, texts, tuples and enums are
compared with `==`.

What is marked [`own` or `view`](sharing.md#sharing-and-copies) has no other name to ask about, so it takes `==`, too. In a
`view list[Item]` the items themselves are still shared, and `items[0] is tea` works. `x is None` works for everything
that may be `None`.

## Bytes, bits and small numbers

`data = b"\x00a"` contains two bytes. `data[1]` is the integer `97`; `data[1:]` is `b"a"`.
`bytes([1, 2])` builds bytes from integers. `text.encode()` and `data.decode() or raise` convert UTF-8;
invalid input raises `ParseError`. `data.hex()` writes hexadecimal digits. `ord` accepts a single byte too.

Write `.5` for `0.5` or `5.` for `5.0`. `+x` leaves a number unchanged.
Use `&`, `|`, `^`, `<<` and `>>` on integers: `flags & 0b100` selects one bit.
`~x` flips all bits, like `x ^ -1`. As in other arithmetic, a small integer widens first: `~u8(0)` is `-1`.
A sized number specifies storage: `u8`, `u16`, `u32`, `u64`, `usize`, `i8`, `i16`, `i32`, `i64`, `f32` or `f64`.
Calculations use `int` or `float`. `sizes.append(u8(n))` checks the range before storing the result.

When you compare a number with a literal of the same kind, the literal takes the number's precision.
For `x: f32 = 0.1`, `x == 0.1`, `0.1 == x`, `x in [0.1]` and `case 0.1:` all use the same rounded value.
For a `bigint`, either side of `==` can be an integer literal larger than 64 bits. A literal between
two comparisons takes their common precision only when both neighbors agree. An out-of-range integer
is not truncated to make a comparison fit: a `u8` is always less than `300`.

This applies to a literal, including its sign, not to a name or a calculation. With the default
64-bit `float`, `wide: float = 0.1` differs from `x` above, and `x - 0.1` is not zero. A list that
has already been built keeps the precision of its elements.

Arithmetic on values of one storage width can go back into that width. For example:

```python
def half(x: f32) -> f32:
    return x / 2
```

The calculation still uses `float`. The result is rounded to `f32` only once, at the return.
The same rule applies to a typed variable, field, list item or argument. At least one operand
must have that width. Other operands must have the same width or be literals that fit exactly.
For `x / n` with `n: int`, use `f32(x / n)` to choose the conversion explicitly. Assigning
to a wider variable and reading it back does not preserve the narrower width.

A fixed-width integer result outside its range stops the program. So does converting a finite
`float` to `f32` when it would become infinite. Floating-point arithmetic itself may produce
infinity; `1e308 * 2.0` gives `inf`. Converting infinity or NaN to `f32` keeps it nonfinite.

Choose a width to call Rust's numeric methods. For an ordinary `int` or `float`, convert first:
`u32(n).rotate_left(3)` rotates 32 bits and `f64(x).to_bits()` gives the full `u64` bit pattern.
A name bound to a method result keeps its Rust width. Chained calls also use that width. In ordinary
calculations the result widens like any other number. `u8(255).wrapping_add(1)` gives zero, unlike
ordinary addition. Display uses the stored integer directly, so `print`, `str`, `repr` and formatted
text keep every bit of a `u64`. Arithmetic still requires its value to fit into `int`.

```python
def show_bits():
    bits = f64(-0.0).to_bits()
    print(bits.to_be_bytes())
    print(f64.from_bits(bits))
    print(u32.from_le_bytes(b"\x00\x01\x00\x00").leading_zeros())
```

`from_be_bytes` and `from_le_bytes` take exactly as many bytes as the type needs. For `usize` this
is the target's pointer size, so use four bytes on wasm32. A wrong length in a literal is a source error.
A wrong length at run time stops the program. The available functions are
stable, safe Rust 1.97 numeric functions taking numbers, booleans or byte arrays and returning those
types, pairs or optional values.

---

[The language: all pages](README.md)
