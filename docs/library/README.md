# The standard library

Modules that come with the compiler. `from std.json import parse` takes a name from one. They are written in Carnelian,
and a program holds only those that it uses: nothing has to be installed, and `carnelian eject` leaves them in the
project as Rust.

Reading and writing files needs none of them: `open`, `read_text`, `write_text` and the ones for bytes are
[part of the language](../language/README.md#files). What Rust brings along is a step away, too, as
[`from rust.std...`](../language/README.md#what-rust-brings-along).

```python
from std.csv import CsvError, parse_dicts
from std.json import Json
from std.math import round_to
from std.seq import grouped


def means(text: str) -> str raises CsvError:
    days = parse_dicts(text) or raise
    fields: dict[str, Json] = {}
    for town, rows in grouped(days, lambda day: day["town"]).items():
        degrees = [float(row["degrees"]) or stop for row in rows]
        fields[town] = Json.Float(round_to(sum(degrees) / len(degrees), 1))
    return Json.Object(fields).to_json(indent=2)
```

## What they have in common

- **A name from Python means what it means there.** `floor` gives an `int`, `round_to(2.675, 2)` is `2.67`, and JSON is
  written with the same digits. `tests/python/library/` compares them with the modules of Python. What does
  something else has another name: `position` gives `None` where `find` would give `-1`.
- **A mistake in the program stops it**, and names the line, as `items[9]` does: `sqrt(-1.0)`, a chunk of 0 items,
  an option that was never declared.
- **Something wrong with what comes from outside is an error** that `raises` shows: a text that is no JSON, a file that is
  not there, an option that the user left out.
- What a function gives is the caller's own. `T | None` says that there may be nothing.

## Data

### `std.json`

| Name | What it does |
|---|---|
| `parse(text)` | the `Json` that a text stands for, or `JsonError` with `line`, `column` and `message` |
| `stringify(value, indent=None)` | the text for it, on one line or on many; `value.to_json(indent)` does the same |
| `Json` | `Null`, `Bool(value)`, `Int(value)`, `Float(value)`, `Text(value)`, `List(items)` or `Object(fields)` |
| `JsonError` | what is wrong with a text, and where |

`match` looks into a `Json`. `value.get("name")` and `value.at(0)` give a part or `None`, and `as_int()`, `as_float()`,
`as_str()`, `as_bool()`, `as_list()`, `as_object()` and `is_null()` ask for one kind. A number without a point and an exponent
is an `Int`, which keeps every digit; one that does not fit is a `JsonError`. Objects keep the order of their fields. At most 128
values may stand in each other.

### `std.csv`

| Name | What it does |
|---|---|
| `parse_rows(text)` | a `list[str]` for each row, or `CsvError` with `line`, `column` and `message` |
| `parse_dicts(text)` | a dict for each row, with the names of the first one |
| `write_rows(rows)` | the text for rows, with quotes where they are needed |
| `write_dicts(headers, rows)` | the same from dicts, with a first row of names |
| `CsvError` | a text that is no CSV |

`delimiter=";"` and `quote="'"` choose other characters. A line ends with `\n` or `\r\n`; what is written has `\r\n`, as in
Python. `read_text` turns `\r\n` within quotes into `\n`, and `read_bytes(path).decode()` keeps it.

### `std.encoding`

| Name | What it does |
|---|---|
| `std.encoding.base64` | `encode`, `decode`, `encode_url`, `decode_url`; `padded=False` goes without `=`; `EncodingError` |
| `std.encoding.hex` | `encode`, `encode_upper`, `decode`, and `digit` for one byte; `HexError` |
| `std.encoding.url` | `percent_encode`, `percent_decode`, `parse_query`, `encode_query`; `UrlError` |

`parse_query` gives the pairs in their order, so that a name may come twice.

### `std.hashlib`

| Name | What it does |
|---|---|
| `sha256`, `sha512` | cryptographic hashes of bytes, returning a `Digest` |
| `md5`, `sha1` | legacy hashes of bytes for checking files, returning a `Digest` |
| `hmac_sha256(key, message)` | HMAC-SHA256 message authentication code, returning a `Digest` |
| `crc32(data, value=0)` | unsigned 32-bit CRC-32 checksum, matching `zlib.crc32` |
| `Sha256(data=None)` | incremental SHA-256 hasher: `update`, `digest`, `hexdigest`, `finish`, `copy` |
| `file_sha256(path)` | SHA-256 of a file read in chunks, or `IoError` |
| `Digest` | `digest()`, `hexdigest()`, `len`, `str`, constant-time `==`, dict key |

**`md5` and `sha1` are for checking files and compatibility, not for security.** Use `sha256`, `sha512`, and
`hmac_sha256` where security matters.

### `std.hash`

Import an algorithm by name, for example `from std.hash import sha256`. Each function hashes `bytes` in one call.
`sha256(data)` returns the same bytes as Python's `hashlib.sha256(data).digest()`. Use `sha256(b"abc").hex()`
for lowercase hexadecimal text or `sha256(text.encode())` to hash a string as UTF-8.

`carnelian run` and Python imports supply the dependencies automatically. For a Cargo project, enable
`features = ["hash"]` on `carnelian-std`. The module covers the named digests in
[RustCrypto's hash collection](https://github.com/RustCrypto/hashes), its
[extendable-output functions](https://github.com/RustCrypto/XOFs) and the
[official BLAKE3 implementation](https://github.com/BLAKE3-team/BLAKE3).

For new checksums, prefer SHA-2, SHA-3 or BLAKE3. Keep MD2, MD4, MD5 and SHA-1 for legacy formats.
`sha1_checked(data)` returns the SHA-1 digest or `None` if the collision detector flags the input.
For password storage, use a [dedicated password hashing algorithm](https://cheatsheetseries.owasp.org/cheatsheets/Password_Storage_Cheat_Sheet.html)
such as Argon2id. The general-purpose hashes here are unsuitable for passwords.

**Fixed-size hashes** take just `data`. Numeric suffixes give the digest length in bits. For Skein the first
number is the state size and the second is the digest size.

| Family | Functions |
|---|---|
| SHA-2 | `sha224`, `sha256`, `sha384`, `sha512`, `sha512_224`, `sha512_256` |
| SHA-3 | `sha3_224`, `sha3_256`, `sha3_384`, `sha3_512` |
| Keccak | `keccak224`, `keccak256`, `keccak384`, `keccak512`, `keccak256_full` (200-byte CryptoNight state) |
| Ascon, Bash and BelT | `ascon_hash256`, `bash_hash256`, `bash_hash384`, `bash_hash512`, `belt_hash` (32 bytes) |
| BLAKE2 | `blake2b128`, `blake2b256`, `blake2b512`, `blake2s128`, `blake2s256` |
| FSB | `fsb160`, `fsb224`, `fsb256`, `fsb384`, `fsb512` |
| GOST94 (32 bytes) | `gost94_crypto_pro`, `gost94_s2015`, `gost94_test`, `gost94_ua` |
| Grøstl | `groestl224`, `groestl256`, `groestl384`, `groestl512` |
| JH | `jh224`, `jh256`, `jh384`, `jh512` |
| Kupyna | `kupyna224`, `kupyna256`, `kupyna384`, `kupyna512` |
| MD (16 bytes) and SHA-1 (20 bytes) | `md2`, `md4`, `md5`, `sha1`, `sha1_checked` |
| RIPEMD | `ripemd128`, `ripemd160`, `ripemd256`, `ripemd320` |
| Shabal | `shabal192`, `shabal224`, `shabal256`, `shabal384`, `shabal512` |
| Skein | `skein256_256`, `skein256_512`, `skein512_256`, `skein512_512`, `skein1024_256`, `skein1024_512`, `skein1024_1024` |
| SM3 and Streebog | `sm3` (32 bytes), `streebog256`, `streebog512` |
| Tiger and Whirlpool | `tiger`, `tiger2` (24 bytes each), `whirlpool` (64 bytes) |

**Variable-size hashes** take a `digest_size` in bytes. The size is part of the algorithm.
For instance, `blake2b(data, digest_size=32)` gives `blake2b256(data)`, which differs from the first 32 bytes of
`blake2b512(data)`.

| Functions | Allowed sizes in bytes |
|---|---|
| `blake2b(data, digest_size=64)`, `groestl(data, digest_size=64)`, `kupyna(data, digest_size=64)` | 1 to 64 |
| `blake2s(data, digest_size=32)` | 1 to 32 |
| `bash_hash(data, digest_size=32)` | multiples of 4 from 4 to 64 |

**Extendable-output functions** take a non-negative `length` in bytes. Asking for more preserves the same
prefix. For example, `shake_128(data, 16)` gives the first 16 bytes of `shake_128(data, 64)`.
Customization strings, function names and headers are bytes. Invalid lengths or parameters stop the program.

| Functions | Options after `data` and `length` |
|---|---|
| `blake3` | `length` defaults to 32 |
| `shake_128`, `shake_256`, `ascon_xof128` | none |
| `cshake_128`, `cshake_256` | `customization=b""`, `function_name=b""`. With both empty the result is SHAKE. |
| `turboshake_128`, `turboshake_256` | `domain=31` from 1 to 127 |
| `kt128`, `kt256` (KangarooTwelve) | `customization=b""` |
| `ascon_cxof128` | `customization=b""` up to 256 bytes |
| `bash_prg_hash` | `level=128` (128, 192 or 256), `capacity=1` (1 or 2), `header=b""` (up to 60 bytes in multiples of 4) |


### `std.uuid`

| Name | What it does |
|---|---|
| `Uuid(data)` | a 128-bit UUID: `as_bytes()`, `hex()`, `version()`, `str`, `==`, `<`, `<=`, dict key |
| `parse_uuid(text)` | parses canonical, compact hex, `{...}` braced, or `urn:uuid:` form, or raises `UuidError` |
| `uuid4()` | random version 4 UUID from the operating system's secure random source, or raises `IoError` |
| `uuid5(namespace, name)` | deterministic version 5 UUID from SHA-1 of `namespace` and UTF-8 `name` |
| `nil_uuid()`, `namespace_dns()`, `namespace_url()`, `namespace_oid()`, `namespace_x500()` | standard RFC 4122 UUIDs |
| `UuidError` | a text that is not a valid UUID |

## Text and lists

### `std.text`

| Name | What it does |
|---|---|
| `split_lines` | the lines, with their ends when `keep_ends=True` |
| `split_once`, `rsplit_once` | what stands before and behind the first or the last separator, or `None` |
| `trim_start`, `trim_end` | `lstrip` and `rstrip` |
| `trim_prefix`, `trim_suffix` | `removeprefix` and `removesuffix` |
| `position`, `last_position`, `count` | where a text is in another, or `None`, and how often |
| `pad_left`, `pad_right`, `center` | a text as wide as wanted: `rjust`, `ljust` and `center` |
| `indent`, `dedent`, `wrap_words` | several lines: something before each, nothing before all, or as wide as wanted |
| `upper_first`, `title_case`, `reverse_chars` | other letters, or the same from the end |
| `is_whitespace`, `is_ascii_digit`, `is_ascii_alpha`, `is_ascii_alnum` | what a text consists of |

### `std.seq`

| Name | What it does |
|---|---|
| `chunked`, `windowed`, `flatten`, `interleave` | lists of lists, and back |
| `grouped`, `frequencies`, `partition` | what belongs together: by a key, by itself, or by yes and no |
| `unique`, `dedup`, `reversed` | each value once, no value twice in a row, from the end |
| `find`, `find_index`, `count_where` | the first item that fits, its place, and how many do |
| `take_while`, `drop_while` | the beginning that fits, and what is behind it |
| `bisect_left`, `bisect_right` | where a value belongs in a sorted list |
| `fold` | one value from all items |

`grouped` puts all items with the same key together. `itertools.groupby` of Python only does that with neighbours.

### `std.collections`

| Name | What it does |
|---|---|
| `Heap(items)` | gives the smallest item first: `push`, `pop`, `peek`, `pop_all` |
| `Deque(items)` | a queue with two ends: `push_back`, `push_front`, `pop_back`, `pop_front`, `front`, `back`, `get`, `to_list` |
| `Counter(items)` | how often each item is there: `counts["a"]`, `add`, `add_many`, `most_common`, `total`, `merge`, `subtract` |

All of them know `len(...)` and `==`. `Heap[int]()` is an empty one. To take the front item from a `list` moves all others,
and a `Deque` does not.

## Numbers

### `std.math`

| Name | What it does |
|---|---|
| `PI`, `E`, `TAU`, `infinity()`, `nan()` | constants |
| `floor`, `ceil`, `trunc` | an `int` below, above, or without what is behind the point |
| `round_to(value, digits)` | `round(value, digits)` of Python |
| `isclose`, `isnan`, `isinf`, `isfinite` | questions about a float |
| `sqrt`, `cbrt`, `pow`, `hypot` | roots and powers |
| `exp`, `exp2`, `log`, `log2`, `log10`, `log_base` | exponents and logarithms |
| `sin`, `cos`, `tan`, `asin`, `acos`, `atan`, `atan2`, `sinh`, `cosh`, `tanh` | angles in radians |
| `degrees`, `radians` | an angle in the other unit |
| `clamp`, `copysign` | a value within two bounds, or with another sign |
| `gcd`, `lcm`, `factorial` | whole numbers |

Where Python raises `ValueError` or `OverflowError`, the program stops. What is not a number, and comes in, comes out again.

### `std.decimal`

| Name | What it does |
|---|---|
| `Decimal(value=0)` | an exact decimal from an `int` |
| `parse_decimal(text)` | an exact decimal from ASCII digits, with an optional sign, point and exponent |
| `DecimalError` | a bad decimal, with `column` counting from one and `message` |
| `int(x)`, `float(x)` | the whole part or the nearest float; also `x.as_int()` and `x.as_float()` |
| `abs(x)`, `x.sqrt()` | magnitude (also `x.abs()`) and square root; `bool(x)` tests for a nonzero amount |
| `round_to(digits)` | rounds to this many places behind the point; negative for tens and above |
| `quantize(other, rounding=ROUND_HALF_EVEN)` | rounds to the last place of `other` |
| `ROUND_HALF_EVEN`, `ROUND_HALF_UP`, `ROUND_HALF_DOWN` | nearest; ties to even, away from zero or toward zero |
| `ROUND_UP`, `ROUND_DOWN`, `ROUND_FLOOR`, `ROUND_CEILING` | away from zero, toward zero, down or up |
| `ROUND_05UP` | away from zero when truncation leaves a 0 or 5, otherwise toward zero |

`+`, `-`, `*` and `/` take two decimals. Arithmetic rounds to 28 significant digits, with ties going to even.
`str` keeps trailing zeros: `1.10` plus `2.20` gives `3.30`. Comparison and dict keys ignore those zeros.
Only finite values are supported. Places run from `1E+999999` down to `1E-1000026`. Text outside that range raises
`DecimalError`. Arithmetic rounds at the smallest place and keeps zero within range. A zero divisor, overflow, or a
`quantize` that would need more than 28 digits stops the program.

### `std.statistics`

| Name | What it does |
|---|---|
| `mean`, `median` | the arithmetic mean and the middle value, both floats |
| `median_low`, `median_high` | the lower and upper middle values |
| `mode`, `multimode` | the first most frequent value, or all of them in order of first appearance |
| `variance`, `stdev` | sample variance and standard deviation, from at least two values |
| `pvariance`, `pstdev` | the same for a whole population, from at least one value |
| `quantiles(data, n=4, method="exclusive")` | the `n - 1` cuts; `"inclusive"` counts the extremes as the ends of the population |
| `correlation(x, y)` | Pearson's correlation coefficient |
| `linear_regression(x, y, proportional=False)` | `(slope, intercept)` of the least squares line; `proportional=True` sets the intercept to zero |

Give a list of finite floats. The two middle values and the modes also work with other ordered types, such as text.
The mean, variance and standard deviation round only the result, so `mean([1e16, 1.0, -1e16])` gives `1.0 / 3.0`.
Only `multimode` accepts an empty list. For the last two functions give at least two pairs.

### `std.random`

| Name | What it does |
|---|---|
| `rng_from_seed(seed)` | an `Rng` that always gives the same values |
| `rng_from_os()` | one that gives other values each time |
| `Rng` | `range(low, high)`, `inclusive(low, high)`, `next_int()`, `next_float()`, `uniform`, `next_bool`, `bytes` |
| `choice`, `sample`, `shuffle` | one item, some of them, or all in another order |

A function that uses an `Rng` changes it, and says so: `def roll(mutable rng: Rng) -> int:`. **None of this is a secret.**
Passwords and tokens belong in `std.secrets`.

### `std.secrets`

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

### `std.fs`

| Name | What it does |
|---|---|
| `exists`, `is_file`, `is_dir`, `file_size` | what is at a path |
| `list_dir`, `all_below` | the names in a folder, or all paths below it |
| `mkdir`, `mkdir_all` | makes a folder, or all that lead to it |
| `copy_file`, `replace` | copies a file, or gives it another path; both replace what is there |
| `append_bytes` | writes behind what is in a file |
| `remove_file`, `remove_dir`, `remove_dir_all` | removes a file, an empty folder, or a folder with everything in it |
| `temp_dir`, `real_path` | the folder for short-lived files, and a path without links and `..` |

Paths are texts, as for `open`. Taking them apart is what `Path` and `PathBuf` of `rust.std.path` do.

### `std.env`

| Name | What it does |
|---|---|
| `args()`, `raw_args()`, `program()` | the words behind the name of the program, all words, and that name |
| `var(name)`, `environ()` | an environment variable or `None`, and all of them |
| `cwd()`, `set_cwd(path)`, `home_dir()` | folders |
| `os_name()`, `arch()` | such as `windows` and `x86_64` |
| `exit_now(code)` | ends the process at once, without `finally` and without what an open file still has to write |

### `std.io`

| Name | What it does |
|---|---|
| `prompt(message)`, `read_line()` | a line from the user, or `None` when there are no more |
| `read_stdin()`, `read_stdin_bytes()` | everything that comes in |
| `write_stdout`, `write_stderr`, `flush_stdout`, `flush_stderr` | writes without a line end, and says when that fails |
| `eprint(text)` | a line for standard error |

### `std.process`

| Name | What it does |
|---|---|
| `run(args, input=None, cwd=None, env=None, timeout=None)` | runs a program directly without a shell, and captures its output |
| `Output` | `code`, `stdout`, `stderr`, `ok()`, `stdout_text()`, `stderr_text()`, `check()` |
| `ProcessError` | raised by `check()` when the exit code is not 0: `code`, `stderr`, `stderr_text()` |
| `TimeoutError` | raised when a program runs past `timeout` and is ended: `command`, `timeout` |

Arguments go straight to the program, so spaces, quotes and shell characters are never interpreted. `run` raises
`IoError` when a program cannot be started and `TimeoutError` on timeout; a non-zero exit code stays in `Output` until
`check()` is called. `env` adds or overrides variables on top of the current process environment. Without an `input` the program finds nothing to
read, not even the keyboard.

### `std.cli`

| Name | What it does |
|---|---|
| `Parser(program, about)` | what a program takes: `flag`, `option`, `positional`, then `parse(args())` |
| `Parsed` | what it got: `flag`, `option`, `option_or`, `option_int`, `option_float`, `options`, `positional`, `positionals`, `rest` |
| `CliError` | what the user wrote wrong |

```python
from std.cli import CliError, Parser
from std.env import args


def main() raises CliError:
    parser = Parser("greet", "Says hello.")
    parser.positional("name", "who it is for")
    parser.option("times", "n", "how often", default="1")
    parser.flag("loud", "l", "in capital letters")

    given = parser.parse(args()) or raise
    if given.help_requested:
        print(parser.help_text())
        return

    text = f"Hello {given.positional('name') or 'you'}"
    for _ in range((given.option_int("times") or raise) or 1):
        print(text.upper() if given.flag("loud") else text)
```

### `std.logging`

| Name | What it does |
|---|---|
| `debug`, `info`, `warning`, `error` | send a message, as in `warning("sold out", module="shop.stock")`; the module defaults to `"root"` |
| `set_level(level)` | chooses the lowest level for standard error, initially `WARNING` |
| `DEBUG`, `INFO`, `WARNING`, `ERROR`, `OFF` | from all messages to none |

Standard error gets a line such as `2026-12-30 05:12:33.123Z WARNING shop.stock: sold out`. The time is UTC.
A Cargo project needs `features = ["log"]` on [its `carnelian-std` dependency](../language/README.md#in-a-cargo-project).

When a Rust host enables `log`, its logger and filters alone decide what to write. The module is both the target and
the module path. `set_level` changes only the output to standard error. No logger is installed or replaced.
The `log` crate does not distinguish a host that sets its maximum level to `Off` from a program with no logger. In
either case messages go to standard error; `set_level(OFF)` silences them. Importing from Python does not send
messages to Python's `logging`.

### `std.time`

| Name | What it does |
|---|---|
| `Instant()` | this moment, for measuring: `elapsed()`, `duration_since(earlier)` |
| `Duration(nanos)` | a span of time: `as_secs()`, `as_secs_float()`, `as_millis()`, `+`, `-`, `<`, `<=` |
| `from_secs`, `from_millis`, `from_micros`, `from_nanos`, `from_secs_float` | makes one |
| `sleep(seconds)`, `sleep_duration(duration)` | waits |
| `unix_timestamp`, `unix_timestamp_millis`, `unix_timestamp_float` | the time since the beginning of 1970 |

A `Duration` is never negative. Taking the longer one from the shorter one stops the program, and `saturating_sub` gives nothing. Use `Duration` for measuring elapsed time and waiting; use `TimeDelta` in `std.datetime` for signed calendar differences.

### `std.datetime`

| Name | What it does |
|---|---|
| `Date(year, month, day)` | a calendar day for years 1 to 9999: `weekday()`, `isoweekday()`, `iso_calendar()`, `day_of_year()`, `to_ordinal()`, `isoformat()`, `strftime`, `replace`, `+`, `-`, `earlier`, `<`, `<=`, `==`, dict key |
| `today()`, `from_ordinal`, `from_iso_calendar` | makes a `Date` from today in UTC, an ordinal, or an ISO week date |
| `TimeDelta(days, seconds, microseconds, ...)` | a signed, normalized span of time: `total_seconds()`, `abs()`, `+`, `-`, `*`, `-x`, `<`, `<=`, `==`, `str` |
| `DateTime(year, month, day, ...)` | a date and time to the microsecond, with `offset_minutes` from UTC or `None`: `date()`, `weekday()`, `isoweekday()`, `iso_calendar()`, `day_of_year()`, `replace`, `with_offset`, `to_offset`, `timestamp()`, `isoformat`, `strftime`, `+`, `-`, `earlier`, `<`, `<=`, `==`, dict key |
| `now_utc()`, `from_timestamp` | makes a `DateTime` from the UTC clock or a Unix timestamp (default offset `0`, UTC) |
| `parse_date(text)`, `parse_datetime(text)` | reads ISO 8601 as `fromisoformat` of Python 3.13 takes it (with offset minutes in `00`–`59`), or raises `DateTimeError` |
| `strptime(text, format)` | reads a `DateTime` using `%Y %m %d %H %M %S %f %z %j %y %a %A %b %B %p %I %%`, or raises `DateTimeError` |
| `DateTimeError` | a text that is not a valid date, time, offset, or format |

`-` gives the difference between two `Date` or two `DateTime` values as a `TimeDelta`, while `+` shifts by a `TimeDelta`. To shift backward, use `day.earlier(delta)` or `day + -delta`; on a `Date`, `Date(2024, 1, 2).earlier(TimeDelta(hours=1))` subtracts whole `delta.days` (giving `2024-01-02`, as in Python's `date - timedelta`), whereas `Date(2024, 1, 2) + -TimeDelta(hours=1)` negates the span first (giving `2024-01-01`).

Use `TimeDelta` for calendar arithmetic and signed differences; use `Duration` in `std.time` for non-negative measurements and sleeps. Comparing or subtracting a `DateTime` with an offset and one without stops the program, as does calling `to_offset` or `timestamp` on one without an offset. Only fixed UTC offsets in minutes are supported; named time zones such as `Asia/Taipei` need the IANA time zone database and are not included.
