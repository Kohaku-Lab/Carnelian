# The language

What the compiler understands today. `grammar.md` holds the whole grammar.

```python
def area(width: int, height: int) -> int:
    return width * height


def _twice(number: int) -> int:
    return number * 2
```

- **Functions.** Each parameter has a type. Without `->` a function gives nothing back. A name that
  begins with `_` stays inside its file; every other function is public in Rust.
- **`int`** goes from -9223372036854775808 to 9223372036854775807. A result that does not fit stops
  the program and names the line.
- **`+`, `-`, `*`**, brackets and calls work as in Python.
- A file is indented with spaces. A line goes on where a bracket is open.
