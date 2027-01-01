# Classes

```python
class Item:
    LIMIT = 100
    name: str
    count: int = 0

    def add(mutable self, n: int):
        self.count = min(self.count + n, self.LIMIT)

    def label(self) -> str:
        return f"{self.name}: {self.count}"
```

`tea = Item("tea")` starts with `count` set to zero. After `tea.add(3)`, `tea.label()` returns `"tea: 3"`.
`count: int = 0` declares a field. Each object gets its own defaults. `LIMIT = 100` declares a class constant.
Class constants follow the same rule as file constants: even `LIMIT = read_limit()` runs just once,
on first use. In a field default like `count: int = LIMIT`, the name refers to the class or an inherited constant.
In a method, use `self.LIMIT` or `Item.LIMIT`; a bare `LIMIT` refers to the file constant.
See [building objects](objects.md#building-objects) for `__init__`, `@classmethod` and `@staticmethod`.

Unlike Python, Carnelian evaluates a default each time you leave out that argument, not when the function
is defined. With `def moved(by: Point = Point(1)) -> int:`, each `moved()` gets a fresh point. The same
goes for fields: `at: Point = Point()` gives each object its own point. Explicit arguments run first,
then missing defaults in declaration order. Defaults can call functions and use constants, but not `self`
or other parameters. Handle a call that can fail with `or stop`.

---

[The language: all pages](README.md)
