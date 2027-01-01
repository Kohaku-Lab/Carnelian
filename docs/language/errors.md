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
| `load_port(path) or raise` | pass the error on |
| `load_port(path) or raise ConfigError("bad port")` | raise a new error with the original as its cause |
| `load_port(path) or stop` | end the program and report the line, error and causes |

Where an error goes, once a call has failed:

```mermaid
flowchart TD
    fails["a call fails"] --> stop{"or stop?"}
    stop -->|yes| ends["the program ends and names the line;<br/>no except or finally runs"]
    stop -->|no| inside{"in a try with an<br/>except that fits?"}
    inside -->|yes| handler["the first except that fits"]
    handler --> after["finally, then the lines below"]
    inside -->|no| up["finally, then the caller"]
    up --> again["the same question there"]
```

One `or raise` covers all failing calls in `int(a) + int(b) or raise`. With no failing call, `or raise` and
`or stop` test truth instead: `name or raise ConfigError("missing name")` rejects an empty string.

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

An error can be a kind of another one. It has the fields of that one before its own:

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

`raise AppError` in a head stands for that error and every kind of it, so name only the one above. The first `except`
that fits gets the error: put `PathError` before `AppError`. A call that can raise `AppError` needs an `except` for that,
or none, as there may be other kinds. In `except AppError as error`, `error` has the fields of `AppError`. A bare `raise`
there passes on the same `PathError`, with what you changed.

A `PathError` can stand wherever an `AppError` is asked for, as in `show(error)` for `def show(error: AppError)`.

An error is a value. Change one (`error.code += 1`) before a list, a field, a `lambda` or another name has it:
each has one of its own, so a change after that is an error.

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
