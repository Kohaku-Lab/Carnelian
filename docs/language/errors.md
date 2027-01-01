# Errors

A function lists the errors it can pass to its caller after `raise`.

```python
class ConfigError(Exception):
    pass


def load_port(path: str) -> int raise ConfigError, ParseError:
    text = read_text(path) or raise ConfigError("cannot read the config")
    return int(text.strip()) or raise
```

| At the call site | On failure |
|---|---|
| `load_port(path) fallback 8080` | use `8080` |
| `load_port(path) or raise` | pass the error on |
| `load_port(path) or raise ConfigError("bad port")` | raise a new error with the original as its cause |
| `load_port(path) or stop` | end the program and report the line, error and causes |

Where an error goes, once a call has failed:

```mermaid
flowchart TD
    fails["a call fails"] --> fallback{"fallback?"}
    fallback -->|yes| right["the value behind it"]
    fallback -->|no| stop{"or stop?"}
    stop -->|yes| ends["the program ends and names the line;<br/>no except or finally runs"]
    stop -->|no| inside{"in a try with an<br/>except that fits?"}
    inside -->|yes| handler["the first except that fits"]
    handler --> after["finally, then the lines below"]
    inside -->|no| up["finally, then the caller"]
    up --> again["the same question there"]
```

`or raise` and `or stop` handle errors only. In `int(a) + int(b) or raise`, either conversion can fail.
`int(text) if ready else 1 or stop` covers the conversion. In `read_line() or raise`, a read error goes to
the caller, but the end of the input is still `None`.

`counts.get(key)` cannot fail. It returns `None` if the key is missing. Test that result explicitly:

```python
class Missing(Exception):
    pass


def count_of(counts: dict[str, int], key: str) -> int raise Missing:
    found = counts.get(key)
    if found is None:
        raise Missing(key)
    return found
```

To stop instead, write `assert found is not None`. Both tests keep a count of zero.

The two-word keywords do not test truth. To reject an empty string, write `if not name:` and raise the error inside.
Ordinary `or` tests truth as in Python. Write `(int(text) or stop) or 5` to replace a successful zero with `5`.

## A value on failure

```python
def parse_port(text: str) -> int:
    return int(text) fallback 8080
```

This means:

```python
def parse_port_by_hand(text: str) -> int:
    try:
        return int(text)
    except Exception:
        return 8080
```

Only a failure runs the right side. `int("0") fallback 8080` gives `0`, and `read_line() fallback ""` keeps
`None` at the end of the input. An out-of-bounds index, an overflow or `or stop` still stops the program.

```python
def defaults(texts: list[str], a: str, b: str):
    ports = [int(t) fallback None for t in texts]
    total = int(a) + int(b) fallback 0
    print(ports, total)


def read_either(first: str, second: str) -> str raise IoError:
    return read_text(first) fallback read_text(second) or raise
```

The two results need a common type, as in a conditional expression. Each port is an `int | None`.
Either conversion can fail in `total`. The second file is read only if the first read fails, and only a
failure of the second read reaches the caller.

To ignore a failure, use `fallback pass` on a line by itself, for example `remove_file(path) fallback pass`
with `remove_file` from `std.fs`.

## Handling an error

```python
def port_or_default(path: str) -> int:
    try:
        port = load_port(path)
    except ConfigError:
        return 8080
    except ParseError as error:
        print(error)
        return 8080
    else:
        return port
    finally:
        print("checked", path)
```

A matching `except` handles a call without `or raise`. `except (A, B)` handles either error. `except Exception`
handles all errors. A bare `raise` passes on the current error. `raise Other() from error` names a cause;
`from None` drops it. An error class without fields takes a message; one with fields takes their values.
`str(error)` is that message, or the class with its fields, as in `Low(level=-3)`, unless the class has a `__str__`.
After `raise Low()` with no message it is empty, as in Python. A program that stops with such an error names its class.

### Errors are values

`raise` takes an error value, whether it comes from a name, a field or a call. The function must list its type or a
parent of that type. The error keeps its actual class. `raise None` is not a bare `raise`.

If `Bad` names an error class you can construct without arguments, `raise Bad` means `raise Bad()`.
The same rule applies to `or raise Bad` and `from Bad`. A local name holding an error still refers to
that error, even when it has the same name as a class.

```python
def invalid(path: str, cause: ConfigError) raise ConfigError:
    problem = ConfigError(f"invalid configuration: {path}")
    raise problem from cause
```

The two expressions in `raise problem from cause` are evaluated once, left to right, like function arguments.
The cause replaces any previous cause. Even `raise problem from problem` adds a single link to the earlier value,
not a cycle. `from None` clears the cause. Changing a field of `problem` later in `finally` does not change the
value already raised.

Rust errors such as `IoError` can be raised or used as a cause. They cannot yet store a cause supplied with `from`:
write `raise problem` or `raise ConfigError("cannot read configuration") from problem`.

### Error subclasses

An error class can inherit from another one. The fields of the parent come first:

```python
class AppError(Exception):
    code: int


class PathError(AppError):
    path: str


def find(path: str) -> str raise AppError:
    if path == "":
        raise PathError(4, path)
    return path


def found(path: str) -> str:
    try:
        return find(path)
    except PathError as error:
        return "no path " + error.path
    except AppError as error:
        return f"error {error.code}"
```

`raise AppError` after the arrow covers `AppError` and every error that inherits from it, so name only the parent. The first
`except` that fits gets the error: put `PathError` before `AppError`. If you handle only `PathError` from such a call, the
program does not compile, as there may be other kinds: add an `except AppError`, too.

In `except AppError as error`, `error` has the fields of `AppError`. A bare `raise` there passes on the same `PathError`, with
what you changed.

A `PathError` can stand wherever an `AppError` is asked for, as in `show(error)` for `def show(error: AppError)`.

An error class can also be a kind of one that Python has: `ValueError`, `TypeError`, `IndexError` or `RuntimeError`.

```python
class BadCount(ValueError):
    pass


def count(text: str) -> int raise BadCount:
    if text == "":
        raise BadCount("no text")
    return len(text)
```

That says what Python catches it as, once it is exported. In Carnelian it is an error like any other: raise and catch
`BadCount`, and not `ValueError`, which does not compile there. `KeyError` and `OSError` write their text in another way,
so they cannot stand there. A class of your own that is called `ValueError` is the one that counts.

Change an error (`error.code += 1`) before you store it in a list or a field, use it in a `lambda` or give it a second name.
Each of these has a copy of its own, so a later change would be lost, and does not compile.

`finally` runs on normal exits, returns and errors. `or stop`, a missing list item or a failed assertion stops
the program directly; `except` does not catch a stop.

## Files

`read_text(path) or raise` reads a whole UTF-8 file. `write_text(path, text)` replaces it. For raw data use
`read_bytes` and `write_bytes`. These operations can raise `IoError`.

```python
def shouted(source: str, target: str) raise IoError:
    with (open(source) or raise) as old, (open(target, "w") or raise) as new:
        for line in old or raise:
            new.write(line.upper()) or raise
```

`open` reads by default. `"w"` replaces the file and `"a"` appends. `file.read()` reads the remaining text.
A loop reads one line at a time, with line endings normalized to `\n`. Writes preserve the supplied endings.
`with` closes files in reverse order. The `or raise` on `open` also covers errors on close.

---

[The language: all pages](README.md)
