# Functions

Read `count: int` as “count is an integer” and `-> int` as “returns an integer”. When a function returns
nothing, omit the arrow or write `-> None`. Both mean the same thing. `cost(3)` uses the default price; `cost(3, price=200)` returns `600`.

The first string in a file, class or function is its documentation. `#` starts a comment.

## Extra arguments and names

```python
def total(base: int, *items: int, scale: int = 1, **options: int) -> int:
    return (base + sum(items) + options.get("extra", 0)) * scale
```

`total(1, 2, 3, scale=2, extra=4)` returns `20`. Inside the function, `items` is the list `[2, 3]` and
`options` is the dict `{"extra": 4}`. Both are read-only.

Parameters after `*items` need names at the call site. A bare `*` does the same without collecting items:
`def show(text: str, *, width: int):` takes `show("tea", width=8)`.

At the call site, `total(1, *numbers, **extras)` unpacks the items and entries. Use a literal list, tuple or
dict with known keys to fill fixed parameters. A variable number of arguments goes to `*items` or `**options`.

---

[The language: all pages](README.md)
