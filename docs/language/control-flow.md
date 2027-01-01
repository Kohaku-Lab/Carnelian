# Conditions and loops

```python
def first_discount(prices: list[int]) -> int:
    for price in prices:
        if 0 < price < 100:
            return price
    return 0
```

`if`, `elif`, `else`, `while`, `break`, `continue` and `pass` work as in Python. A variable first assigned in
an `if` must have a value on every path that reaches its next use. `price if available else 0` selects one value.

Zero, empty collections, empty text and `None` are false. `bool(x)` asks the same question as `if x:`.
`and` and `or` stop as soon as the result is known and return one of their operands. `not` returns a bool.

`if (n := len(prices)) > 3:` computes the length once. Both branches and the code below can use `n`.
A name introduced by `elif` gets its value when that test runs. In `if`, `elif` and `while`, `:=` must be
the first value tested, not an operand that `and` or `or` can skip.

`while (line := next_line()) is not None:` reads once per test, including after `continue`.
Inside that loop `line` is not `None` unless reassigned. After the loop it has its full declared or
inferred type: the final test may have assigned `None`, or `break` may have kept an earlier value.

A `for` loop can walk a collection, text, bytes or an object with `__iter__`. Use `range(3)` for `0, 1, 2`,
`reversed(items)` to start at the end and `enumerate(items, start=1)` to number items. Combine them:
`for i, (name, price) in enumerate(zip(names, prices)):`. To change the length of a list as you go, loop over
its original items with `for item in items[:]:`. A dict or a set that gets or loses entries in its own loop stops
the program at the next step, also where Python skips entries without a word. Go through `list(prices)` to do that.

---

[The language: all pages](README.md)
