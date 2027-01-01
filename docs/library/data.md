# Data

## `std.json`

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

## `std.http`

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

## `std.sqlite`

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
  changes to protected settings such as `foreign_keys`, `journal_mode` and `count_changes`.
  `PRAGMA foreign_keys = ON` is accepted: foreign keys are already on. A transaction is
  single-use: entering the same manager twice stops the program. If SQLite itself aborts a transaction,
  no more statements can run until the block ends.
- `SqliteError` has `message`, `code` (the extended SQLite code or `None`) and `is_constraint`.

Use `int` for INTEGER, `float` for REAL or INTEGER, `bool` for INTEGER 0 or 1, `str` for UTF-8 TEXT and
`bytes` for BLOB. NaN cannot be bound. Dates and times use ISO text, UUIDs their canonical text and simple enum
variants their names. **Declare `Decimal` and `bigint` columns as TEXT** and avoid numeric calculations in SQL
when the value must stay exact. Numeric affinity may round the value even if SQLite ultimately stores an
INTEGER. Reading an INTEGER gives its stored digits, not the original ones. REAL is rejected for both types.
Text sorts lexically.

## `std.csv`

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

## `std.encoding`

With `from std.encoding.base64 import encode`, `encode(b"tea")` gives `"dGVh"`.

| Module | Calls |
|---|---|
| `std.encoding.base64` | `encode(data, padded=True)`, `decode(text, padded=True)`; `EncodingError` |
| URL-safe Base64 | `encode_url(data, padded=True)`, `decode_url(text, padded=True)`; use `padded=False` without `=` |
| `std.encoding.hex` | `encode(data)`, `encode_upper(data)`, `decode(text)`, `digit(letter)` for one byte; `HexError` |
| `std.encoding.url` | `percent_encode(text)`, `percent_decode(text)`, `parse_query(query)`, `encode_query(pairs)`; `UrlError` |

`parse_query` gives the pairs in their order, so that a name may come twice.

## `std.bytes`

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

## `std.hashlib`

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

A Cargo project needs `features = ["hashlib"]` on [its `carnelian-std` dependency](../rust/cargo-project.md).

## `std.uuid`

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

---

[The standard library: all pages](README.md)
