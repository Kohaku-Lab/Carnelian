# Changes, sharing and copies

## What a function changes

A function reads its arguments by default. `mutable` marks an argument it changes. The same applies to `self`.

```python
def restock(mutable items: list[Item], count: int):
    for item in items:
        item.add(count)
```

`restock(items, 2)` changes the caller's items. A method can also change a fresh object if you use the result:
`roll = Rng(42).randint(1, 6)` uses a generator from `std.random`. Give the object a name if you want to keep
the change instead.

## Sharing and copies

`b = a` gives a list another name. After `b.sort()`, both names show the sorted items. The same applies to fields
and items: `row = rows[0]` refers to the first row, and after `rows.append(a)` a change of `a` shows in `rows`.
An object in two lists is one object. This is as in Python, and needs no word.

Use `clone` to keep an independent copy, including nested values:

```python
def two_rows() -> list[list[str]]:
    row = ["free", "free"]
    rows = [clone(row)]
    row[1] = "taken"
    rows.append(row)
    return rows
```

The copy has everything once, as `copy.deepcopy` of Python does: an object that stands in two places of `a` is
one object in both places of `clone(a)`. A function in it is the same one in the copy, with
all that it uses. An iterator cannot be copied, nor an object that has one in a field.

Two words make a place faster. Without them a program means the same, so add them where time matters.

| Before a type | A parameter | What the caller has afterwards |
|---|---|---|
| nothing | is shared; the function may keep it | the same thing |
| [`view`](#only-lent) | is lent for the call; the function cannot keep it | the same thing |
| [`own`](#to-hand-over) | is handed over | nothing; using the name again is an error |

Numbers, texts, bytes, tuples and enums never change, so nobody can tell whether they are shared. They do not take
`view`. `own str` saves a copy of a text that the function keeps.

### Only lent

`view` before a list, dict, set or object lends it. With `mutable`, the function can change it as well:

```python
def in_stock(items: view list[Item]) -> int:
    return sum(item.count for item in items)


def fill(mutable counts: view list[int], n: int):
    for i in range(len(counts)):
        counts[i] = n
```

If a list changes through another name while a function has a `view` of it, the program stops and names the line.

### Results to look at

A result can be a `view`, too. It refers to part of an input, and the caller can read it but not change it:

```python
class Stock:
    items: list[Item]

    def first(self) -> view Item | None:
        return self.items[0] if self.items else None

    def available(self) -> list[view Item]:
        return [item for item in self.items if item.count > 0]
```

`list[view Item]` is a new list of the same items. You can also build it with `append`, `extend` and `insert`,
or sort and join such lists.

An `own` item or field cannot be such a result: return its number with `-> int`, or `clone(self.items[0])`.

### What is copied

`carnelian explain shop.crn` lists the copies that a program makes, why, and which of them are in a loop. Most are
texts: a text that a function keeps or returns is copied unless it is [handed over](#to-hand-over) as `own str`.

### To hand over

`own` before a parameter takes the thing itself, for a function that keeps it or uses it up:

```python
def remember(mutable history: list[Item], item: own Item):
    history.append(item)
```

After `remember(history, tea)`, `tea` has no value any more. If something else still has the item, such as another
list, the program stops there instead of making a copy.

`own` also stands before a result, a field, or what a list or a dict holds. `list[own Item]` keeps the items
themselves in the list, next to each other, instead of pointers to them:

```python
def restocked(names: view list[str]) -> own list[own Item]:
    items: list[own Item] = [Item(name) for name in names]
    first = items[0]
    first.count = 5
    return items
```

`first` still refers to the first item. While a name does that, the program stops if the item would move, as with
`items.pop(0)` or `items.sort()`, also in a function that got the list. An item is in one such list only: `items.copy()` is an error, and
`[clone(item) for item in items]` makes a second list. A class cannot have an `own` field of itself, which would
have no end: write `next: Node | None`, or `children: own list[own Node]`.

A function with a `view list[Item]` takes a `list[own Item]` as well if it leaves the items with the list.
It can read `items[0].count` or, with `mutable`, change it. To give the first item back, return `clone(items[0])`.
The same goes for the values of a `view dict[str, Item]`. Such a function cannot yet use the list as a whole, as
`items.sort()` or `f"{items}"` do, or change one item while another has a name; write `view list[own Item]` for that. A plain `list[Item]` is one that the function may keep,
so it does not take a `list[own Item]`.

## Speed

Loops over numbers and objects gain most over Python. [Speed](../speed.md) has measurements, and how to repeat them.

- Each `str` that goes into a list or a set is copied. Group by integers where there are many repeated texts.
- `text[i]` counts characters from the start of the text, so walk a long text with `for ch in text:`.
- `view` before a list, and `own` for what is in it, save time in a loop over many objects.
- Python takes longer to get at a field of a Carnelian object than at one of its own. Let a function in Carnelian go through
  many objects, and give Python the result.

---

[The language: all pages](README.md)
