# Texts

```python
def receipt(name: str, price: float) -> str:
    return f"{name:<12} {price:,.2f}"
```

`receipt("tea", 1250.0)` left-aligns the name in 12 characters and writes the price as `1,250.00`.
Use `>` to align right, `^` to center, `f"{n:05}"` for leading zeros and `f"{part:.1%}"` for a percentage.
`repr(name)` and `f"{name!r}"` include quotes and escapes: `repr("tea")` gives `"'tea'"`.
Of an error it gives the name and what it holds, as in `PathError(path='a')`, also where `str` gives a text of its own.
`f"{name=}"` adds the name as well. `f"{name=!s}"` prints the name and value without the quotes.

Use `f"{name:>{width}}"` to take the width from a variable. `f"{price:{width + 1}.{digits}f}"` evaluates
`price`, `width + 1` and `digits` once each, in that order. Width must be an `int` from 0 to 999, and
precision an `int` from 0 to 99. A size outside its range stops the program at the field.

For `int` and `bigint`, use `b` for binary, `o` for octal and `x` or `X` for hexadecimal. `#` includes
the base prefix. `+` shows the sign of a number even when it is positive. For example, `f"{42:+#08x}"`
gives `+0x0002a` and `f"{-42:08X}"` gives `-000002A`.

`f"{0.125:.2e}"` gives `1.25e-01`. `g` uses significant digits (six by default) and chooses ordinary
or exponential notation after rounding. `f"{999999.5:g}"` gives `1e+06`. `#` keeps the decimal point
and trailing zeros. `E` and `G` use uppercase letters.

- Use either quote, triple quotes for multiple lines and raw strings such as `r"C:\tea"` for literal backslashes.
- Write `"\N{SNOWMAN}"` for `"☃"` or `"\U0001F600"` for `"😀"`. Use `b"\xff"` for a non-ASCII byte.
- Combine `r` with `b`, `f` or `t` in either order. `rf"\n{name}"` keeps the backslash and still inserts the name.
- Adjacent literals join: `"tea " "shop"` gives `"tea shop"`. You can also join f-strings or adjacent byte literals.
- `len("café")` is `4`. Indexes and slices count characters: `"café"[-1]` is `"é"`. `ord("é")` is `233` and
  `chr(233)` returns `"é"`.
- `"-" * 3` repeats text. `", ".join(names)` joins a list of strings. `line.strip().split()` removes surrounding
  whitespace and splits the line into words.

`text.replace(old, new, count)` replaces at most `count` non-overlapping matches from the left in `str`
or `bytes`. A negative count replaces every match. `"aaa".replace("a", "b", 2)` gives `"bba"`.

`name.endswith((".jpg", ".png"))` checks either suffix. `startswith` also accepts a tuple of choices.
All the choices must be strings for `str`, or byte strings for `bytes`.

| Task | Methods |
|---|---|
| Split or replace | `split`, `splitlines`, `chars`, `replace`, `strip`, `removeprefix`, `removesuffix` |
| Search | `startswith`, `endswith`, `find`, `index`, `count` |
| Change case or width | `lower`, `upper`, `title`, `capitalize`, `zfill`, `ljust`, `rjust`, `center` |
| Test characters | `isdigit`, `isalpha`, `isspace` |

`print(*names, sep=", ", end="!")` prints a comma-separated list ending in `!` instead of a newline.
`name = input("Name: ") or stop` reads one line without its ending. End of input raises `IoError`.

## Templates

`f"<p>{name}</p>"` makes a `str`. `t"<p>{name}</p>"` keeps the two pieces of text separate from `name`.
The [HTML example](../../examples/language/templates/templates.crn) escapes the value without escaping the tags:

```python
def html(page: Template[str | int]) -> str:
    parts: list[str] = []
    for text, value in zip(page.strings, page.values):
        parts.append(text)
        parts.append(str(value).replace("&", "&amp;").replace("<", "&lt;").replace(">", "&gt;"))
    parts.append(page.strings[-1])
    return "".join(parts)
```

For `name = "Tea & <milk>"`, `html(t"<p>{name}</p>")` gives `"<p>Tea &amp; &lt;milk&gt;</p>"`.
This example escapes text between tags, not URLs or attributes.

- `strings` and `values` are read-only. There is one more string than values: `zip` leaves the final string,
  here `"</p>"`, for the last `append`. Adjacent values have `""` between them.
- Each expression runs once, from left to right. The receiver gets the values, not their formatted text.
  Use an f-string instead for `!r`, `!s`, `:spec` or `=`.
- `Template[V]` accepts a `V` at each position. Without an annotation, mixed values infer a union:
  `t"{name}: {2}"` has type `Template[str | int]`. With no values, supply the type: `title: Template[str] = t"Menu"`.
- If every value is `None`, write the type too: `page: Template[int | None] = t"{None}"`.
- Use `t"""..."""` across lines. Write `{{` and `}}` for literal braces.

You can pass a saved template to a function if every possible value fits the type it accepts.
For example, `Template[int | str]` fits `Template[any Named | None]` if `int` and `str` implement
`Named`. A conversion makes a new template, keeps the same objects in it and leaves the original
usable. A function may borrow the new template for the call. To borrow from it afterwards, name the
converted template first. A writable list of templates still requires the same element type.

The sequences borrow the template. Use `s = page.values` locally, or pass it to a `view list[V]`
parameter. Keep the same template until the last use of `s`. To return a list, keep it across `await`,
choose between two templates or change the list, use `list(page.values)`. This copies the outer list
only. `page.values[0].hp += 1` changes the original player. `t"{clone(player)}"` keeps a separate one.

Rust sees `carnelian_std::Template<V>` with `strings()` and `values()` returning slices. A function
exported to Python can use templates inside, but cannot take or return one.

---

[The language: all pages](README.md)
