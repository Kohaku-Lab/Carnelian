# The standard library

Modules that come with the compiler. `from std.json import parse` takes a name from one. They are written in Carnelian,
and a program holds only those that it uses. `carnelian eject` leaves them in the project as Rust.

Reading and writing files needs none of them: `open`, `read_text`, `write_text` and the ones for bytes are
[part of the language](../language/README.md#files). What Rust brings along is a step away, too, as
[`from rust.std...`](../language/rust.md#what-rust-brings-along).

## Find a module by task

| I want to… | Start here |
|---|---|
| Read or write data | [JSON](#stdjson), [CSV](#stdcsv), [Base64, hex and URLs](#stdencoding), [binary data](#stdbytes) |
| Keep data in a database | [SQLite](#stdsqlite) |
| Call a web API or download a file | [HTTP](#stdhttp) |
| Work with text | [Text](#stdtext), [regular expressions](#stdregex), [differences](#stddiff) |
| Work with lists | [Sequences](#stdseq), [iterators](#stditertools), [queues and counters](#stdcollections) |
| Calculate | [Math](#stdmath), [decimal amounts](#stddecimal), [statistics](#stdstatistics) |
| Pick a sample or make a token | [Random samples](#stdrandom), [secure tokens](#stdsecrets) |
| Check data or generate an ID | [Hashes and checksums](#stdhashlib), [UUIDs](#stduuid) |
| Work with the system | [Files and folders](#stdfs), [paths](#stdpath), [environment](#stdenv), [processes](#stdprocess), [Ctrl+C](#stdsignal) |
| Build a command-line tool | [Arguments](#stdcli), [input and output](#stdio), [colors and keys](#stdterm), [logging](#stdlogging) |
| Work with time | [Dates](#stddatetime), [elapsed time and sleep](#stdtime), [benchmarks](#stdbench) |

## Example: average temperatures by town

```python
from std.csv import CsvError, parse_dicts
from std.json import Json
from std.math import round_to
from std.seq import grouped


def means(text: str) -> str raise CsvError:
    days = parse_dicts(text) or raise
    fields: dict[str, Json] = {}
    for town, rows in grouped(days, lambda day: day["town"]).items():
        degrees = [float(row["degrees"]) or stop for row in rows]
        fields[town] = Json.Float(round_to(sum(degrees) / len(degrees), 1))
    return Json.Object(fields).to_json(indent=2)
```

## What they have in common

- **Use Python's names for the same meanings.** Differences are noted below. For example, `position` gives `None`
  where `find` gives `-1`.
- **A mistake in the program stops it**, and names the line, as `items[9]` does: `sqrt(-1.0)`, a chunk of 0 items,
  an option that was never declared.
- **Something wrong with what comes from outside is an error** that `raise` shows: a text that is no JSON, a file that is
  not there, an option that the user left out.
- What a function gives is the caller's own. `T | None` says that there may be nothing.
- Fields of standard library classes are read-only. To change a date, write `day = day.replace(year=2027)`.

## Data

### `std.json`

`user = parse_json[User](text) or raise` reads a class by field name. For a settings file, reject misspelled keys
with `parse_json[Config](read_text(path) or raise, allow_extra=False) or raise`.

A missing field gets its declared default, or `None` for an optional field. An explicit `null` means `None`.
Objects can contain other objects, lists and dictionaries with string keys. An error names the field, for example
`orders[2].customer.id: expected int, got "unknown"`.

`bigint` reads and writes JSON integers of any size. `Decimal` reads numbers and strings exactly and writes
strings to preserve every digit, including trailing zeros. `Date` and `DateTime` use ISO 8601 strings, and
`Uuid` writes lowercase text with hyphens. An enum without fields uses the exact name of each variant.
To match a word in JSON or CSV, give the variant that name.

| Name | What it does |
|---|---|
| `parse_json[T](text, allow_extra=True)` | reads a typed value; unknown fields are ignored by default |
| `to_json(value, indent=None)` | writes public fields as JSON text in declaration order |
| `read_json(path)` | reads one value, or raises `IoError` or `JsonError` |
| `write_json(path, value, indent=None)` | writes one value as UTF-8, replacing any previous contents, or raises `IoError` |
| `parse(text)` | the `Json` that a text stands for, or `JsonError` with `line`, `column` and `message` |
| `stringify(value, indent=None)` | the text for it, on one line or on many; `value.to_json(indent)` does the same |
| `Json` | `Null`, `Bool(value)`, `Int(value)`, `Float(value)`, `Text(value)`, `List(items)` or `Object(fields)` |
| `JsonError` | what is wrong with a text, and where |

`match` looks into a `Json`. `value.get("name")` and `value.at(0)` give a part or `None`, and `as_int()`, `as_float()`,
`as_str()`, `as_bool()`, `as_list()`, `as_object()` and `is_null()` ask for one kind. A number without a point and an exponent
is an `Int`, which keeps every digit; one that does not fit is a `JsonError`. Objects keep the order of their fields. At most 128
values may stand in each other.

### `std.http`

`users = get_json[list[User]](url) or raise` fetches JSON and reads each object by field name.
To send an object, use `reply = post_json(url, order) or raise` and `receipt = reply.json[Receipt]() or raise`.

| Name | What it does |
|---|---|
| `get(url)` | returns a `Response` after following up to ten redirects |
| `get_json[T](url, allow_extra=True)` | reads a successful response as `T`, with the same rules as `parse_json[T]` |
| `post_json(url, value)` | sends JSON and returns a `Response` without following redirects |
| `download(url, path)` | streams a GET into a file, replacing it only after the download succeeds |
| `Response` | `status`, `body` as bytes, `header(name)` (case-insensitive, or `None`), `text()` and `json[T](allow_extra=True)` |
| `HttpError` | `message`, `status` (`None` before a response arrives) and `timed_out` |

All four requests take `headers` (a dictionary of strings) and `timeout` (30 seconds by default).
For `download`, the timeout applies separately to DNS lookup, connecting and each read; for the other three
it covers the whole request, including redirects and reading the body.
GET drops `Authorization` when the host changes. A status outside 200–299
raises `HttpError`. Pass `check=False` to `get` or `post_json` to read the response instead.

`text()` raises `ParseError` for invalid UTF-8. Use `reply.json[T]()` to include the URL in JSON errors
alongside the line, column and field path.
`download` raises `IoError` for local file errors. HTTPS uses the system certificates. On Linux, building
programs that use `std.http` needs the OpenSSL development files and `pkg-config` (`libssl-dev` and
`pkg-config` on Ubuntu).

### `std.sqlite`

`connect(path, timeout=5.0)` opens a `Database`. Use `":memory:"` for a temporary database. Foreign keys are on.
The timeout is how long to wait for a lock, in seconds. The last handle closes the connection.

```crn
from std.sqlite import SqliteError, connect


class User:
    name: str
    age: int


def register(path: str, users: list[User]) -> list[User] raise SqliteError:
    db = connect(path) or raise
    db.execute(t"create table if not exists users(name text unique, age integer)") or raise
    with (db.transaction() or raise):
        for user in users:
            db.execute(t"insert into users values ({user.name}, {user.age})") or raise
    return db.rows[User](t"select age, name from users order by name") or raise
```

Use one statement per call. A `Template[any SqlValue | None]` keeps the SQL separate from the values.
Write `{user.name}` without quotes, even for `O'Neil`. A hole stands for a value, never a column name or a
piece of SQL. Do not add placeholders or use the reserved prefix `:crn_`.

- `db.execute(statement)` returns the number of rows changed directly, excluding triggers, or zero for DDL.
- `db.rows[T](statement, allow_extra=True)` returns a list. `rows[int]` needs one integer column. For a class,
  match public fields by exact column name, using `AS` for aliases. A missing column takes its field default
  or `None` if optional. A present `NULL` needs an optional field. Duplicate names are errors, as are extra
  columns with `allow_extra=False`. Use `rows` for `RETURNING`: the write may precede a conversion error.
- `db.transaction()` starts one `Transaction` on this connection. A normal exit, including `return` or `break`,
  commits it. An error leaving the block, cancellation or a stop rolls it back. Catch errors **outside** if
  the whole block should roll back. Nested transactions and manual transaction control are rejected, as are
  changes to protected settings such as `foreign_keys`, `journal_mode` and `count_changes`. A transaction is
  single-use: entering the same manager twice stops the program. If SQLite itself aborts a transaction,
  no more statements can run until the block ends.
- `SqliteError` has `message`, `code` (the extended SQLite code or `None`) and `is_constraint`.

Use `int` for INTEGER, `float` for REAL or INTEGER, `bool` for INTEGER 0 or 1, `str` for UTF-8 TEXT and
`bytes` for BLOB. NaN cannot be bound. Dates and times use ISO text, UUIDs their canonical text and simple enum
variants their names. **Declare `Decimal` and `bigint` columns as TEXT** and avoid numeric calculations in SQL
when the value must stay exact. Numeric affinity may round the value even if SQLite ultimately stores an
INTEGER. Reading an INTEGER gives its stored digits, not the original ones. REAL is rejected for both types.
Text sorts lexically.

### `std.csv`

`rows = read_dicts("sales.csv") or raise` uses the first row as field names.

| Name | What it does |
|---|---|
| `parse_csv[Sale](text)` | a `list[Sale]`, matching header names to public fields |
| `to_csv(sales)` | the header and one row per object, in field declaration order |
| `read_rows(path)`, `read_dicts(path)` | lists or dictionaries from a UTF-8 file |
| `parse_rows(text)`, `parse_dicts(text)` | the same from text |
| `write_rows(rows)` | CSV text with quotes where needed |
| `write_dicts(headers, rows)` | CSV text with a first row of field names |
| `CsvError` | what is wrong with the CSV, with `line`, `column` and `message` |

Use `sales = parse_csv[Sale](text) or raise` for classes with `str`, `int`, `bigint`, `float`, `bool`,
`Decimal`, `Date`, `DateTime`, `Uuid` or enum fields without data. Any of these can be optional.
A missing column uses the field default, then `None` for an optional field. Duplicate names, missing required
columns and rows of the wrong width raise `CsvError`. Extra columns are ignored; pass `allow_extra=False` to reject them.

For `str | None`, a bare empty field is `None` and `""` is an empty string. For other optional fields both mean
`None`. Booleans are `true` or `false`, in any case. A blank line is an empty field in a one-column table and
is skipped in wider tables. `to_csv` writes the header even for an empty list.

All functions take `delimiter=","` and `quote='"'`. Readers preserve line breaks within quotes; writers end rows
with `\r\n`. Reading a file can also raise `IoError` or `ParseError` for invalid UTF-8.

### `std.encoding`

With `from std.encoding.base64 import encode`, `encode(b"tea")` gives `"dGVh"`.

| Module | Calls |
|---|---|
| `std.encoding.base64` | `encode(data, padded=True)`, `decode(text, padded=True)`; `EncodingError` |
| URL-safe Base64 | `encode_url(data, padded=True)`, `decode_url(text, padded=True)`; use `padded=False` without `=` |
| `std.encoding.hex` | `encode(data)`, `encode_upper(data)`, `decode(text)`, `digit(letter)` for one byte; `HexError` |
| `std.encoding.url` | `percent_encode(text)`, `percent_decode(text)`, `parse_query(query)`, `encode_query(pairs)`; `UrlError` |

`parse_query` gives the pairs in their order, so that a name may come twice.

### `std.bytes`

`reader = ByteReader(data, ByteOrder.Big)` starts at the first byte. `reader.read_uint(4) or raise` reads four bytes.

| Name | What it does |
|---|---|
| `ByteOrder.Big`, `ByteOrder.Little` | most or least significant byte first |
| `ByteReader(data, order)` | `read_uint(width)`, `read_int(width)`, `read_float(width)` |
| `read_bytes(count)`, `read_text(count)` | reads that many bytes as raw data or UTF-8 |
| `position()`, `remaining()`, `skip(count)`, `read_rest()` | reports or advances the cursor |
| `ByteBuffer(order, capacity=0)` | `write_uint(value, width)`, `write_int(value, width)`, `write_float(value, width)` |
| `write_bytes(data)`, `write_text(text)` | appends raw bytes or UTF-8 text |
| `to_bytes()`, `len(buffer)`, `clear()` | copies the bytes, counts them or empties the buffer |
| `BytesError` | an integer does not fit or there are too few bytes left |

Width counts bytes: 1–8 for integers, 4 or 8 for floats. An invalid width or negative count stops the program.
`read_text` raises `ParseError` for invalid UTF-8. Failed reads leave the cursor in place. For all 64 unsigned
bits, keep the result as `value: u64 = reader.read_uint(8) or raise`. `write_uint` takes a `u64` or an integer literal.

### `std.hashlib`

`sha256(data).hexdigest()` gives a SHA-256 digest as lowercase hexadecimal text.

| Name | What it does |
|---|---|
| `sha224(data=b"")`, `sha256(data=b"")`, `sha384(data=b"")`, `sha512(data=b"")` | SHA-2 hashes of bytes |
| `sha3_224(data=b"")`, `sha3_256(data=b"")`, `sha3_384(data=b"")`, `sha3_512(data=b"")` | SHA-3 hashes of bytes |
| `md5(data=b"")`, `sha1(data=b"")` | legacy hashes for compatibility, **not for security** |
| `blake2b(data=b"", digest_size=64)`, `blake2s(data=b"", digest_size=32)` | 1–64 or 1–32 bytes respectively |
| `blake3(data=b"", length=32)` | BLAKE3 with `length` output bytes |
| `Hash(name, data=b"")` | any of the hashes above by name, such as `Hash("sha256")` |
| `shake_128(data=b"")`, `shake_256(data=b"")` | a `Shake` hash with `digest(length)` and `hexdigest(length)`; length counts bytes |
| `file_digest(path, digest)` | a `Hash` of a file read in chunks, or `IoError`; `digest` is the algorithm name |
| `hmac(key, message, digestmod)` | a `Hash` for message authentication; `digestmod` names any `Hash` algorithm except `blake3` |
| `crc32(data, value=0)` | unsigned 32-bit CRC-32 checksum, matching `zlib.crc32` |

```python
from std.hashlib import file_digest, hmac, sha3_256
from std.secrets import compare_digest


def check(path: str, key: bytes, tag: bytes) -> bool raise IoError:
    content = file_digest(path, "sha256") or raise
    expected = hmac(key, content.digest(), "sha256")
    return compare_digest(expected.digest(), tag)


def joined(first: bytes, second: bytes) -> str:
    h = sha3_256(first)
    h.update(second)
    return h.hexdigest()
```

`sha256()` starts empty and `sha256(data)` starts with `data`. Every hash has `name`, `digest_size` (zero for
SHAKE), `update(data)` and `copy()`. `digest()` gives bytes and `hexdigest()` lowercase hexadecimal text. Neither
changes the hash. An unknown name stops the program and lists the choices.

Two `Hash` values compare equal when their algorithm and current digest match. For authentication,
compare the bytes in constant time with `std.secrets.compare_digest`.

A Cargo project needs `features = ["hashlib"]` on [its `carnelian-std` dependency](../language/rust.md#in-a-cargo-project).

### `std.uuid`

`identifier = uuid4() or raise` makes a random ID. Write a known ID as `Uuid("550e8400-e29b-41d4-a716-446655440000")`.
Invalid input stops the program. For input from outside, use `parse_uuid(text) or raise`.
`str(identifier)` includes hyphens; `identifier.hex()` omits them.

| Name | What it does |
|---|---|
| `Uuid(data)` | a UUID from text or 16 big-endian bytes: `as_bytes()`, `hex()`, `version()`, `str`, `==`, `<`, `<=`, dict key |
| `parse_uuid(text)` | parses canonical, compact hex, `{...}` braced, or `urn:uuid:` form, or raises `UuidError` |
| `uuid4()` | random version 4 UUID from the operating system's secure random source, or raises `IoError` |
| `uuid5(namespace, name)` | deterministic version 5 UUID from SHA-1 of `namespace` and UTF-8 `name` |
| `nil_uuid()`, `namespace_dns()`, `namespace_url()`, `namespace_oid()`, `namespace_x500()` | standard RFC 4122 UUIDs |
| `UuidError` | a text that is not a valid UUID |

A Cargo project needs `features = ["hashlib", "random"]` for `std.uuid`.

## Text and lists

### `std.text`

`split_once("a=b=c", "=")` gives `("a", "b=c")`.

| Name | What it does |
|---|---|
| `split_lines(text, keep_ends=False)` | the lines, optionally with their endings |
| `split_once(text, separator)`, `rsplit_once(text, separator)` | split at the first or last separator, or give `None` |
| `position(text, needle, start=0)`, `last_position(text, needle)` | index or `None` where `text.find(needle)` gives `-1` |
| `indent(text, prefix, skip_blank=True)`, `dedent(text)` | add a prefix to lines or remove common indentation |
| `wrap_words(text, width)` | a list of lines wrapped at word boundaries |
| `upper_first(text)`, `title_case(text)`, `reverse_chars(text)` | capitalize the first letter, title-case words or reverse text |
| `is_ascii_digit(text)`, `is_ascii_alpha(text)`, `is_ascii_alnum(text)` | test the characters |

Use string methods for `text.lstrip()`, `text.rstrip()`, `text.isspace()`, `text.removeprefix(prefix)`,
`text.removesuffix(suffix)` and `text.count(needle)`. To pad on the left, use `text.rjust(width)`;
to pad on the right, use `text.ljust(width)`. `text.center(width, "-")` pads on both sides.

`upper_first("aBC")` gives `"ABC"`; `"aBC".capitalize()` gives `"Abc"`.

### `std.regex`

`find(r"\d+", "é12")` finds `12` at character positions `1:3`.

| Name | What it does |
|---|---|
| `is_match(pattern, text)` | whether the pattern matches anywhere in the text |
| `find(pattern, text)`, `find_iter(pattern, text)` | the first `Match` or `None`, or an iterator over non-overlapping matches |
| `Match` | `text`, `start`, `end`; the match owns its text and counts characters as in `text[start:end]` |
| `replace_first(pattern, text, replacement)`, `replace_all(pattern, text, replacement)` | replace one or all matches |
| `split(pattern, text)` | the pieces between matches |
| `Regex(pattern)` | a compiled pattern with the same methods, as in `digits.find(text)` |
| `parse_regex(text)` | a compiled pattern from external input, or `RegexError` |

`find_iter` compiles the pattern immediately and searches on demand. Positions count characters, not Rust byte offsets.
Use `list(find_iter(pattern, text))` to keep the matches. An invalid pattern stops the program. Use `parse_regex` for patterns supplied by users. Patterns follow
[Rust regex syntax](https://docs.rs/regex/latest/regex/#syntax). In replacements `$1` and `${name}` refer to
captured text and `$$` gives a dollar sign. In a Cargo project run `cargo add regex`.

### `std.itertools`

`list(islice(count(5, 2), 4))` gives `[5, 7, 9, 11]`. The tools return iterators. Use `next` or `for` to
read one item at a time. `list` needs a finite source.

Pass a list or an iterator that can advance without raising. Each list argument starts a separate walk of the
original list. Passing an iterator shares its current position. For other sources, write `(x for x in source)`.

| Call | What it gives |
|---|---|
| `count(start=0, step=1)` | integers, adding the step on each advance |
| `cycle(items)` | the first pass as it arrives, then replays of the saved items; an empty input ends immediately |
| `repeat(object, times)` | the same object each time; omit `times` to repeat indefinitely |
| `chain(first, second)` | both sources in order; also accepts any number of same-type lists |
| `accumulate(items, func, initial=...)` | running results with a binary function, or running integer sums without `func` |
| `pairwise(items)` | overlapping pairs; zero or one item gives no pairs |
| `islice(items, stop)`, `islice(items, start, stop, step)` | a slice with nonnegative indices and a positive step (default 1); `None` for stop means no limit |
| `takewhile(predicate, items)`, `dropwhile(predicate, items)` | the matching prefix or the items after it |
| `filterfalse(predicate, items)` | the items for which the predicate is false |
| `starmap(function, items)` | the results of calling a two-argument function on each pair |
| `groupby(items, key=...)` | a key and an iterator for each consecutive run; the key defaults to the item |
| `zip_longest(first, second, fillvalue=...)` | pairs through the longer input, using `None` for missing items by default |
| `product(first, second)` | every pair, with the right input changing fastest; collects both finite inputs at the call |

`takewhile` consumes the first item that fails the test. `dropwhile` gives that item and never tests another.
`islice` consumes skipped items only as requested. Exhausting it consumes up to the larger of start and stop.
`cycle` keeps all the items seen so far. Each advancing `groupby` invalidates the previous group, even if the
same key occurs again. Collect a group before asking for the next one if you need to keep its items.

A custom accumulator takes and returns the item type. Omit `initial` for optional items. For `zip_longest`,
use same-type inputs and an explicit fill value if items can be `None`. Without a fill value the two item
types may differ. `product` and `zip_longest` take two sources. Batches and combinations of variable tuple
length are not available. Use `std.seq.chunked` for a list of lists.

### `std.seq`

For `xs = [1, 1, 2, 1]`, `unique(xs)` gives `[1, 2]` and `remove_adjacent_duplicates(xs)` gives `[1, 2, 1]`.

| Name | What it does |
|---|---|
| `unique(items)` | keeps the first occurrence of each key, in order |
| `remove_adjacent_duplicates(items)` | keeps the first item of each run of equal items |
| `chunked(items, size)` | splits a list into groups; the last may be shorter |
| `windowed(items, size, step=1)` | gives full windows starting `step` items apart |
| `flatten(groups)`, `interleave(first, second)`, `reversed(items)` | joins groups, alternates two lists, or reverses a list |
| `grouped(items, key)`, `frequencies(items)` | groups by a key or counts each item |
| `partition(items, predicate)` | two lists: matches first, then the rest |
| `find(items, predicate)`, `find_index(items, predicate)` | the first match or its index, or `None` |
| `count_where(items, predicate)` | counts matches |
| `bisect_left(items, value)`, `bisect_right(items, value)` | insertion index before or after equals in sorted items |
| `reduce(step, items, initial)` | combine items from left to right; an empty input gives `initial` |

`reduce` accepts a list or an iterator without errors and requires an initial value.
`grouped` puts all items with the same key together. `std.itertools.groupby` only does that with neighbours.

### `std.collections`

`Counter(["tea", "tea", "milk"]).most_common(1)` gives `[("tea", 2)]`.

| Name | What it does |
|---|---|
| `Heap(items=[])` | smallest first: `push(item)`, `peek()`, `pop()`, `pop_all()` |
| `Deque(items=[])` | queue at both ends: `appendleft(item)`, `append(item)`, `popleft()`, `pop()` |
| `d[0]`, `d[-1]`, `d[i]`, `d.to_list()` | read a deque without removing anything |
| `clear()`, `is_empty()` | empty a heap or deque, or check whether it is empty |
| `Counter(items=[])` | counts occurrences: `counts["tea"]`, `most_common(n=None)`, `total()`, `keys()`, `items()` |
| `counts[item] += 1`, `update(items)`, `subtract(other)` | count an item, add counts or subtract another counter |

An empty deque cannot be popped. An invalid subscript stops the program, just as for a list.
A missing counter key reads as zero without adding the key. `update` counts items of a list or adds the counts
from a dictionary or another counter. Ties in `most_common` keep first-seen order. Zero and negative counts stay.

All of them know `len(...)` and `==`. `Heap[int]()` is an empty one. To take the front item from a `list` moves all others,
and a `Deque` does not.

### `std.diff`

`diff_lines("tea", "milk")` gives `[Change.Delete("tea"), Change.Insert("milk")]`.

| Name | What it does |
|---|---|
| `Change` | `Equal(line)`, `Insert(line)` or `Delete(line)` |
| `diff_lines(before, after)` | the changes between two texts, ignoring line endings |
| `unified_diff(before, after, from_label="before", to_label="after", context=3)` | a patch that keeps line endings and marks a missing final newline |

A Cargo project needs `features = ["diff"]` on [its `carnelian-std` dependency](../language/rust.md#in-a-cargo-project).

## Numbers

### `std.math`

`hypot(3, 4)` gives `5.0`.

| Name | What it does |
|---|---|
| `PI`, `E`, `TAU`, `inf`, `nan` | constants |
| `floor(value)`, `ceil(value)`, `trunc(value)` | round down, up or towards zero to an `int` |
| `round_to(value, digits)` | `round(value, digits)` of Python |
| `isclose(left, right, rel_tol=1e-9, abs_tol=0.0)` | compare within a tolerance |
| `isnan(value)`, `isinf(value)`, `isfinite(value)` | test a float |
| `sqrt(value)`, `cbrt(value)`, `pow(value, exponent)`, `hypot(across, up)` | roots, powers and distance |
| `exp(value)`, `exp2(value)`, `log(value)`, `log2(value)`, `log10(value)`, `log_base(value, base)` | exponents and logarithms |
| `sin(angle)`, `cos(angle)`, `tan(angle)` | angles in radians |
| `asin(value)`, `acos(value)`, `atan(value)`, `atan2(up, across)` | angles in radians as results |
| `sinh(value)`, `cosh(value)`, `tanh(value)` | hyperbolic functions |
| `degrees(angle)`, `radians(angle)` | an angle in the other unit |
| `clamp(value, low, high)`, `copysign(magnitude, sign)` | a value within two bounds or with another sign |
| `gcd(left, right)`, `lcm(left, right)`, `factorial(value)` | whole numbers |

Where Python raises `ValueError` or `OverflowError`, the program stops. What is not a number, and comes in, comes out again.

### `std.decimal`

`price = Decimal("2.50")` keeps both decimal places. Invalid text stops the program.
For input from outside, use `price = parse_decimal(text) or raise`.
`price.round_to(2)` rounds to cents. `price.round_to(2, rounding=ROUND_UP)` rounds away from zero.

| Name | What it does |
|---|---|
| `Decimal(value=0)` | an exact decimal from an `int` or `str` |
| `parse_decimal(text)` | an exact decimal from ASCII digits, with an optional sign, point and exponent |
| `DecimalError` | a bad decimal, with `column` counting from one and `message` |
| `int(x)`, `float(x)` | the whole part or the nearest float; also `x.as_int()` and `x.as_float()` |
| `abs(x)`, `x.sqrt()` | magnitude (also `x.abs()`) and square root; `bool(x)` tests for a nonzero amount |
| `round_to(digits, rounding=ROUND_HALF_EVEN)` | rounds to this many places behind the point; negative for tens and above |
| `quantize(other, rounding=ROUND_HALF_EVEN)` | rounds to the last place of `other` |
| `ROUND_HALF_EVEN`, `ROUND_HALF_UP`, `ROUND_HALF_DOWN` | nearest; ties to even, away from zero or toward zero |
| `ROUND_UP`, `ROUND_DOWN`, `ROUND_FLOOR`, `ROUND_CEILING` | away from zero, toward zero, down or up |
| `ROUND_05UP` | away from zero when truncation leaves a 0 or 5, otherwise toward zero |

`+`, `-`, `*` and `/` take two decimals. Arithmetic rounds to 28 significant digits, with ties going to even.
`str` keeps trailing zeros: `1.10` plus `2.20` gives `3.30`. Comparison and dict keys ignore those zeros.
Only finite values are supported. Places run from `1E+999999` down to `1E-1000026`. `parse_decimal` raises
`DecimalError` for text outside that range. Arithmetic rounds at the smallest place and keeps zero within range.
A zero divisor, overflow, or a `quantize` that would need more than 28 digits stops the program.

### `std.statistics`

`percentile([10.0, 20.0], 95)` gives `19.5`.

| Name | What it does |
|---|---|
| `mean(data)`, `median(data)` | the arithmetic mean and the middle value, both floats |
| `median_low(data)`, `median_high(data)` | the lower and upper middle values |
| `mode(data)`, `multimode(data)` | the first most frequent value, or all of them in order of first appearance |
| `variance(data)`, `stdev(data)` | sample variance and standard deviation, from at least two values |
| `pvariance(data)`, `pstdev(data)` | the same for a whole population, from at least one value |
| `percentile(data, percent)` | linear interpolation from the minimum (0) to the maximum (100); `percent` is an integer |
| `quantiles(data, n=4, method="exclusive")` | the `n - 1` cuts; `"inclusive"` counts the extremes as the ends of the population |
| `correlation(x, y)` | Pearson's correlation coefficient |
| `linear_regression(x, y, proportional=False)` | `(slope, intercept)` of the least squares line; `proportional=True` sets the intercept to zero |

Give a list of finite floats. The two middle values and the modes also work with other ordered types, such as text.
The mean, variance and standard deviation round only the result, so `mean([1e16, 1.0, -1e16])` gives `1.0 / 3.0`.
Only `multimode` accepts an empty list. For the last two functions give at least two pairs.

### `std.bench`

`measure(100, work)` calls `work()` once to warm up and times the next 100 calls.

| Name | What it does |
|---|---|
| `Stats` | stores `runs`, `min_ms`, `median_ms`, `mean_ms`, `p95_ms`, `max_ms` and `stdev_ms` |
| `summarize(samples)` | the `Stats` of times in milliseconds |
| `measure(runs, work, warmup=1)` | makes `warmup` untimed calls, times `runs` calls with `std.time.Instant` and returns `Stats` |
| `speedup(baseline_ms, candidate_ms)` | how many times faster the candidate is |

Give back what the function works out, or Rust may leave the work out. For a file write, return the byte count.
Use `warmup=0` to skip the warmup. Measure an optimized build.

`print(stats)` shows them in one line. `p95_ms` is `percentile(samples, 95)` from
[`std.statistics`](#stdstatistics). `stdev_ms` is the sample standard deviation, or `0.0` for one sample.

### `std.random`

| Name | What it does |
|---|---|
| `randint(low, high)` | an integer from `low` to `high`, both included |
| `random()` | a float from 0.0 up to and without 1.0 |
| `uniform(low, high)` | a float between both |
| `choice(items)`, `sample(items, count)` | one of the items, or `count` of them, none twice |
| `shuffle(items)` | puts a list in random order |
| `randbytes(count)` | that many bytes |
| `Rng(seed)` | the same as methods, with the same values for the same seed: `rng = Rng(42)`, then `rng.randint(1, 6)` |

The functions give other values each time. Where a test or a game has to come out the same again, make an `Rng` and hand
it on. Its values are the same on every system, and are not those of `random.Random(42)` in Python. A function that uses
one changes it, and says so: `def roll(mutable rng: Rng) -> int:`.

**None of this is a secret.** Passwords and tokens belong in `std.secrets`.

### `std.secrets`

`token = token_urlsafe() or raise` makes a token for a URL. `nbytes` counts input bytes, not output characters.

| Name | What it does |
|---|---|
| `token_bytes(nbytes=32)` | `nbytes` cryptographically strong random bytes from the operating system, or `IoError` |
| `token_hex(nbytes=32)` | lowercase hexadecimal token (`2 * nbytes` characters), or `IoError` |
| `token_urlsafe(nbytes=32)` | URL-safe Base64 token without `=` padding, or `IoError` |
| `randbelow(exclusive_upper_bound)` | unbiased random integer in `[0, exclusive_upper_bound)`, or `IoError` |
| `choice(items)` | randomly chosen element from a non-empty list, or `IoError` |
| `compare_digest(left, right)` | constant-time comparison of two byte sequences |

All randomness comes from the operating system's cryptographic random source. A negative count, a non-positive bound,
or an empty list stops the program.

## The system

### `std.term`

`print(bold(red("failed")))` shows plain text when redirected, with `NO_COLOR` set or on a `dumb` terminal.

| Name | What it does |
|---|---|
| `bold(text)`, `dim(text)`, `italic(text)`, `underline(text)` | change emphasis |
| `red(text)`, `green(text)`, `yellow(text)`, `blue(text)`, `magenta(text)`, `cyan(text)`, `white(text)`, `gray(text)` | change color |
| `rgb(text, red, green, blue)`, `on_rgb(text, red, green, blue)` | foreground and background, each component from 0 to 255 |
| `is_tty()`, `size()` | whether stdout is a terminal, and its `(columns, rows)` or `None` |
| `clear_screen()`, `move_to(row, column)` | clear the screen or move the cursor, counting from one |
| `read_key()`, `poll_key(timeout_ms=0)` | a character or a name like `"up"` or `"enter"`; polling gives `None` on timeout |
| `with Screen():` | use a temporary screen with the cursor hidden and keyboard echo off |

Keys arrive without pressing Enter. Reading from a pipe raises `IoError`. Ctrl+C restores the terminal and exits,
or sets the flag if the program has called `std.signal.interrupted()`.


### `std.fs`

`names = list_dir(".") or raise` gives the names in the current folder, in alphabetical order.

| Name | What it does |
|---|---|
| `exists(path)`, `is_file(path)`, `is_dir(path)`, `file_size(path)` | what is at a path and its size in bytes |
| `list_dir(path)` | the names in this folder only |
| `list_tree(path)` | all paths below it, each folder before its contents, without following links |
| `create_dir(path)`, `create_dir_all(path)` | makes a folder, or all that lead to it |
| `copy_file(source, target)`, `replace(source, target)` | copies or moves a file, replacing any existing target file |
| `append_text(path, text)`, `append_bytes(path, data)` | appends UTF-8 text or bytes without a newline, creating the file if needed |
| `remove_file(path)`, `remove_dir(path)`, `remove_dir_all(path)` | removes a file, an empty folder, or a whole tree |
| `temp_dir()`, `real_path(path)` | the folder for short-lived files, and a path without links and `..` |

`list_dir` collects and sorts names. `copy_file` refuses to overwrite its source when it can identify the same file.
On non-Unix systems it compares canonical paths and may not recognize two hard links to the same file.

Paths are texts, as for `open`. Taking them apart is what `std.path` does.

### `std.path`

`join(root, "reports", name)` gives a path you can pass to `open` or `std.fs`.

| Name | What it does |
|---|---|
| `join(base, *parts)` | joins the parts in order; an absolute path starts over |
| `parent(path)`, `name(path)` | the containing directory and final file name |
| `stem(path)`, `suffix(path)` | `tea.tar.gz` gives `tea.tar` and `.gz` |
| `with_name(path, new_name)` | replaces the final name with one file name |
| `with_suffix(path, suffix)` | replaces the suffix with `.txt`, or removes it with `""` |
| `parts(path)`, `separator()`, `is_absolute(path)` | components, host separator and whether the path is absolute |
| `relative_to(path, base)` | the remaining path under `base`, `.` for `base` itself, or `None` |

As in Python 3.14, `suffix("a.")` gives `"."`, while `suffix("..env")` gives `""`.
A nonempty suffix must include its leading dot.
These calls follow the host's path rules without opening files. On Unix, `\` is part of a name.
`relative_to` checks whole components and rejects `..` in the remainder. It does not follow links;
use `real_path` from `std.fs` to resolve them.

### `std.env`

`variable_or("HOST", "localhost")` gives the default only when `HOST` is absent, not when its value is empty.

| Name | What it does |
|---|---|
| `args()`, `raw_args()`, `program()` | the words behind the name of the program, all words, and that name |
| `variable(name)`, `variable_or(name, default)` | an environment variable, or `None` or the default if absent |
| `environ()` | all environment variables as a dictionary |
| `cwd()`, `set_cwd(path)`, `home_dir()` | folders |
| `os_name()`, `arch()` | such as `windows` and `x86_64` |
| `exit_now(code)` | ends the process at once, without `finally` and without what an open file still has to write |

### `std.io`

`name = prompt("Name: ") or raise` reads one line, or gives `None` at end of input.

| Name | What it does |
|---|---|
| `prompt(message)`, `read_line()` | a line from the user, or `None` when there are no more |
| `read_stdin()`, `read_stdin_bytes()` | everything that comes in |
| `write_stdout(text)`, `write_stderr(text)`, `flush_stdout()`, `flush_stderr()` | writes without a line end, and says when that fails |
| `eprint(text)` | a line for standard error |

### `std.process`

`version = output_of(["git", "--version"]) or raise` keeps the final newline.

| Name | What it does |
|---|---|
| `output_of(command)` | standard output as UTF-8 text, or `ProcessError` on a nonzero exit |
| `run(args, input=None, cwd=None, env=None, timeout=None)` | runs a program directly without a shell, and captures its output |
| `Output` | `code`, `stdout`, `stderr`, `ok()`, `stdout_text()`, `stderr_text()`, `check()` |
| `ProcessError` | raised by `check()` when the exit code is not 0: `code`, `stderr`, `stderr_text()` |
| `TimeoutError` | raised when a program runs past `timeout` and is ended: `command`, `timeout` |

Arguments go straight to the program, so spaces, quotes and shell characters are never interpreted. `run` raises
`IoError` when a program cannot be started and `TimeoutError` on timeout; a non-zero exit code stays in `Output` until
`check()` is called. `env` adds or overrides variables on top of the current process environment. Without an `input` the program finds nothing to
read, not even the keyboard.

### `std.cli`

`given = parser.parse() or raise` reads the command line. `parser.parse([])` explicitly parses no arguments.

| Name | What it does |
|---|---|
| `Parser(name, description="")` | a command with `-h` and `--help` built in |
| `flag(name, short="", help="")` | declares a switch |
| `option(name, short="", help="", default=None, required=False, multiple=False)` | declares an option that takes a value |
| `positional(name, help="", required=True, multiple=False)` | declares an argument by position |
| `keep_rest()`, `help_text()` | accepts words after `--`, or gives the usage text |
| `parse(argv=None)` | gives a `Parsed` from arguments without the program name |
| `Parsed` | `help_requested`, `flag(name)`, `option(name)`, `option_or(name, fallback)`, `option_int(name)`, `option_float(name)`, `options(name)`, `positional(name)`, `positionals(name)`, `rest()` |
| `CliError` | what the user wrote wrong |

```python
from std.cli import CliError, Parser


def main() raise CliError:
    parser = Parser("greet", "Says hello.")
    parser.positional("name", "who it is for")
    parser.option("times", "n", "how often", default="1")
    parser.flag("loud", "l", "in capital letters")

    given = parser.parse() or raise
    if given.help_requested:
        print(parser.help_text())
        return

    text = f"Hello {given.positional('name') or 'you'}"
    for _ in range((given.option_int("times") or raise) or 1):
        print(text.upper() if given.flag("loud") else text)
```

### `std.logging`

`warning("sold out")` reports a warning from the default logger.

| Name | What it does |
|---|---|
| `debug`, `info`, `warning`, `error` | each takes `(message, module="root", fields={})` |
| `log(level, message, module="root", fields={})` | send a message at the given severity |
| `set_level(level)`, `level()` | set or read the lowest level for standard error, initially `WARNING` |
| `is_enabled(level, module="root")` | whether this message would reach the current destination |
| `DEBUG`, `INFO`, `WARNING`, `ERROR`, `OFF` | from all messages to none; `OFF` is a threshold only |
| `parse_level(text)` | one of the five levels by name, ignoring case, or `None`; also accepts `warn` and `err` |
| `Logger(name="root", level=None, fields={})` | a logger with a name, a local threshold and fields for every message |

`shop = Logger("shop.stock", fields={"item": "green tea"})` binds an item to every message.
`shop.warning("sold out", fields={"count": "0"})` writes a line such as
`2026-12-30 05:12:33.123Z WARNING shop.stock: sold out item="green tea" count=0`. The time is UTC.
Names and messages escape line breaks and control characters, leaving backslashes alone. Field keys and values
are strings. Empty strings and those with whitespace, controls, `=`, `"` or `\` are quoted, with quotes and
backslashes escaped inside them.

A `Logger` has the same logging methods without `module`. Its `level()` is the local threshold; `set_level(None)`
returns to the global one. `with_field(key, value)` and `with_fields(fields)` give independent loggers. Fields on
an individual message override bound fields without changing their order. `format_record(level, message, fields={})`
gives the line without the time, even for messages that would be filtered out.

A Cargo project needs `features = ["log"]` on [its `carnelian-std` dependency](../language/rust.md#in-a-cargo-project).

When a Rust host enables `log`, its logger and filters alone decide what to write. The module is both the target and
the module path. The host receives the original message in `Record::args()` and unescaped fields in
`Record::key_values()`; the host chooses how to format them. Both global and local thresholds apply only to
standard error. No logger is installed or replaced.
The `log` crate does not distinguish a host that sets its maximum level to `Off` from a program with no logger. In
either case messages go to standard error; `set_level(OFF)` silences them. Importing from Python does not send
messages to Python's `logging`.

### `std.time`

`seconds(0.25)` gives the same duration as `milliseconds(250)`. To time work, save `start = Instant()` and read
`start.elapsed().total_seconds()` afterwards.

| Name | What it does |
|---|---|
| `Instant()` | reads a monotonic clock; `elapsed()` and `duration_since(earlier)` give a `Duration` |
| `seconds(value)` | a duration rounded to the nearest nanosecond |
| `milliseconds(value)`, `microseconds(value)`, `nanoseconds(value)` | a duration from an integer count |
| `Duration(nanos)` | a non-negative span; supports `+`, `-`, `<`, `<=`, `==` and `is_zero()`, and prints as `1.5ms` |
| `total_seconds()` | seconds including the fraction |
| `whole_seconds()`, `whole_milliseconds()`, `whole_microseconds()`, `whole_nanoseconds()` | whole units, dropping any fraction |
| `saturating_sub(other)` | subtracts `other`, giving `Duration(0)` where `-` would go negative and stop |
| `sleep(value)`, `sleep_duration(duration)` | waits for a number of seconds or a duration |
| `unix_timestamp()`, `unix_timestamp_millis()`, `unix_timestamp_float()` | whole seconds, milliseconds or fractional seconds since 1970-01-01 UTC |

### `std.datetime`

`today_utc()` gives today's date in UTC. For tomorrow, use `today_utc() + TimeDelta(days=1)`.

| Name | What it does |
|---|---|
| `Date(year, month, day)` | a calendar day in years 1 to 9999 |
| `from_ordinal(ordinal)`, `from_iso_calendar(year, week, weekday)` | a date from an ordinal or ISO week date |
| `DateTime(year, month, day, hour=0, minute=0, second=0, microsecond=0, offset_minutes=None)` | a date and time with an optional UTC offset |
| `now_utc()`, `from_timestamp(seconds, offset_minutes=0)` | a `DateTime` from the clock or a Unix timestamp |
| `TimeDelta(days=0, seconds=0, microseconds=0, milliseconds=0, minutes=0, hours=0, weeks=0)` | a signed span with `total_seconds()` and `abs()` |
| `replace_offset(offset_minutes)` | keeps the clock reading: `12:00+00:00` with `480` becomes `12:00+08:00` |
| `to_offset(offset_minutes)` | keeps the instant: `12:00+00:00` with `480` becomes `20:00+08:00` |
| `parse_date(text)`, `parse_datetime(text)` | reads ISO 8601 as `fromisoformat` of Python 3.13 takes it (with offset minutes in `00`–`59`), or raises `DateTimeError` |
| `strptime(text, format)` | reads a `DateTime` using `%Y %m %d %H %M %S %f %z %j %y %a %A %b %B %p %I %%`, or raises `DateTimeError` |
| `DateTimeError` | a text that is not a valid date, time, offset, or format |

Both types are dict keys and support `weekday()`, `isoweekday()`, `iso_calendar()`, `day_of_year()`, `isoformat()`,
`strftime(format)` and `replace(year=..., month=..., day=...)`. `Date` adds `to_ordinal()`. `DateTime` adds `date()`,
`timestamp()` and a separator for `isoformat(sep="T")`. Offsets are fixed minutes, not named time zones.
Comparing or subtracting two times requires both to have an offset or both to omit it. `timestamp()` and `to_offset`
need an offset.

Subtract two dates or two datetimes for a `TimeDelta`. `+` shifts forward and `earlier(delta)` shifts backward.
A date uses the whole days of the span: `Date(2024, 1, 2).earlier(TimeDelta(hours=1))` stays on January 2,
while adding `-TimeDelta(hours=1)` uses the normalized day count of `-1` and gives January 1.

### `std.signal`

`while not interrupted():` lets a loop finish its current step on Ctrl+C. Put cleanup after the loop or in `finally`.

The first call starts watching for the whole process and stops the program if installation fails. After Ctrl+C,
`interrupted()` stays true. A second interrupt exits immediately with status 130. On Windows, Ctrl+Break counts too.

A Cargo project needs `features = ["signal"]` on its `carnelian-std` dependency.
