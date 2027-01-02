# The system

## `std.term`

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

## `std.fs`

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

## `std.path`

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

## `std.env`

`variable_or("HOST", "localhost")` gives the default only when `HOST` is absent, not when its value is empty.

| Name | What it does |
|---|---|
| `args()`, `raw_args()`, `program()` | the words behind the name of the program, all words, and that name |
| `variable(name)`, `variable_or(name, default)` | an environment variable, or `None` or the default if absent |
| `environ()` | all environment variables as a dictionary |
| `cwd()`, `set_cwd(path)`, `home_dir()` | folders |
| `os_name()`, `arch()` | such as `windows` and `x86_64` |
| `exit_now(code)` | ends the process at once, without `finally` and without what an open file still has to write |

Nothing below `exit_now(code)` runs, so a branch that ends with it needs no value for the names of the others.

## `std.io`

`name = prompt("Name: ") or raise` reads one line, or gives `None` at end of input.

| Name | What it does |
|---|---|
| `prompt(message)`, `read_line()` | a line from the user, or `None` when there are no more |
| `read_stdin()`, `read_stdin_bytes()` | everything that comes in |
| `write_stdout(text)`, `write_stderr(text)`, `flush_stdout()`, `flush_stderr()` | writes without a line end, and says when that fails |
| `eprint(text)` | a line for standard error |

## `std.process`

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

## `std.cli`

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

## `std.logging`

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

A Cargo project needs `features = ["log"]` on [its `carnelian-std` dependency](../rust/cargo-project.md).

When a Rust host enables `log`, its logger and filters alone decide what to write. The module is both the target and
the module path. The host receives the original message in `Record::args()` and unescaped fields in
`Record::key_values()`; the host chooses how to format them. Both global and local thresholds apply only to
standard error. No logger is installed or replaced.
The `log` crate does not distinguish a host that sets its maximum level to `Off` from a program with no logger. In
either case messages go to standard error; `set_level(OFF)` silences them. Importing from Python does not send
messages to Python's `logging`.

## `std.signal`

`while not interrupted():` lets a loop finish its current step on Ctrl+C. Put cleanup after the loop or in `finally`.

The first call starts watching for the whole process and stops the program if installation fails. After Ctrl+C,
`interrupted()` stays true. A second interrupt exits immediately with status 130. On Windows, Ctrl+Break counts too.

A Cargo project needs `features = ["signal"]` on its `carnelian-std` dependency.

---

[The standard library: all pages](README.md)
