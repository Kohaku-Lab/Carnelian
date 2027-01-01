# Your first program

You need the command `carnelian`. [Install](install.md) says how to get it.

## One file

Save this as `guests.crn`:

```python
def greeting(name: str, visits: int = 1) -> str:
    if visits > 1:
        return f"Welcome back, {name}!"
    return f"Hello, {name}!"


def main():
    visits = {"Ann": 3, "Bo": 1}
    for name, count in visits.items():
        print(greeting(name, count))
```

```console
$ carnelian run guests.crn
Welcome back, Ann!
Hello, Bo!
```

`main()` is where a program begins. Parameters and results have types. Inside a function the compiler works them out.

## A mistake

Write `visits = {"Ann": "3"}` instead, and nothing runs. `carnelian check guests.crn` says which line is wrong, and why.
An [editor](../../editors/vscode/README.md) shows the same while you write.

## A call that can fail

A file may be missing, and a text may be no number. Save this as `count.crn`:

```python
def read_count(path: str) -> int raise IoError, ParseError:
    text = read_text(path) or raise
    return int(text.strip()) or raise


def main():
    try:
        print(read_count("count.txt"))
    except IoError:
        print("there is no count.txt")
    except ParseError as error:
        print(f"count.txt holds no number: {error}")
```

`raise IoError, ParseError` in the first line tells the caller what can go wrong. `or raise` passes an error on. Leave one of
them out, and the program does not compile. Without the file, this prints `there is no count.txt`.

## A project

One file is enough for a script. A project has tests, several files and the crates that you choose:

```console
$ carnelian new shop
Created shop/
  cd shop
  carnelian run src/shop.crn
  cargo test
```

It is an ordinary Cargo project. `cargo run` runs it, `cargo add regex` adds a crate, and `cargo test` runs every function whose
name begins with `test_`. `carnelian new shop --lib` starts a library for Rust, and `--python` a package for Python.

## Go on

- [Coming from Python](from-python.md): what is different
- [The language](../language/README.md): the rest of it
- [Examples](../../examples/README.md): one file for each topic
- [Limits](limits.md): what does not work yet
