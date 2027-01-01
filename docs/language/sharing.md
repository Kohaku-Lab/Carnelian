# Changes, sharing and copies

## What a function changes

A function reads its arguments by default. `mutable` marks an argument it changes. The same applies to `self`.

```python
def restock(mutable items: list[Item], count: int):
    for item in items:
        item.add(count)
```

For something that may be missing write `mutable items: list[Item] | None`, which can have `= None` as its default.

`restock(items, 2)` changes the caller's items. A method can also change a fresh object if you use the result:
`roll = Rng(42).randint(1, 6)` uses a generator from `std.random`. Give the object a name if you want to keep
the change instead.

## Sharing and copies

`b = a` gives a list another name. After `b.sort()`, both names show the sorted items. The same applies to fields
and items: `row = rows[0]` refers to the first row, and after `rows.append(a)` a change of `a` shows in `rows`.
An object in two lists is one object. All of this is as in Python.

Use `clone` to keep an independent copy, including nested values:

```python
def two_rows() -> list[list[str]]:
    row = ["free", "free"]
    rows = [clone(row)]
    row[1] = "taken"
    rows.append(row)
    return rows
```

It works like `copy.deepcopy` in Python. An object that is in two places of `a` is one object in both places of
`clone(a)`. A function is not copied: both use the same one. An iterator cannot be copied, and neither can an object
that has one in a field.

`view` and `own` make a program faster. They do not change what it computes, so add them only where time matters.

| Before a type | A parameter | What the caller has afterwards |
|---|---|---|
| nothing | is shared; the function may keep it | the same object |
| [`view`](#lend-with-view) | is lent for the call; the function cannot keep it | the same object |
| [`own`](#hand-over-with-own) | is handed over | nothing; using the name again is an error |

Numbers, texts, bytes, tuples and enums never change, so it makes no difference whether they are shared, and they do not
take `view`. `own str` avoids copying a text that the function keeps.

### Lend with `view`

`view` before a list, dict, set or object lends it. With `mutable`, the function can change it as well:

```python
def in_stock(items: view list[Item]) -> int:
    return sum(item.count for item in items)


def fill(mutable counts: view list[int], n: int):
    for i in range(len(counts)):
        counts[i] = n
```

If a list changes through another name while a function has a `view` of it, the program stops and names the line.

### Results that are only read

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
texts: a text that a function keeps or returns is copied unless it is [handed over](#hand-over-with-own) as `own str`.

### Hand over with `own`

`own` before a parameter moves the object into the function. Use it when the function keeps the object or uses it up:

```python
def remember(mutable history: list[Item], item: own Item):
    history.append(item)
```

After `remember(history, tea)`, the name `tea` cannot be used any more. If something else still holds the item, such as
another list, the program stops at that line instead of making a copy.

`own` also stands before a result, a field, or what a list or a dict holds. A `list[Item]` holds
pointers to its items. A `list[own Item]` holds the items themselves, next to each other in memory:

```python
def restocked(names: view list[str]) -> own list[own Item]:
    items: list[own Item] = [Item(name) for name in names]
    first = items[0]
    first.count = 5
    return items
```

`first` still refers to the first item. While it does, the item must not move: `items.pop(0)` and `items.sort()` stop the
program, in this function or in one that gets the list.

An item can be in only one such list. `items.copy()` is an error, and `[clone(item) for item in items]` makes a second list
of copies. A class cannot have an `own` field of its own type, as it would never end. Write `next: Node | None`, or
`children: own list[own Node]`.

A loop can pass items from an `own list[own Item]` parameter to a new owner, for example another list.
It does this only when the loop is the last use of the list and no other handle remains. Leaving the loop
early releases the remaining items. A loop that just reads items borrows the list instead.

```python
def keep_stock(items: own list[own Item]) -> own list[own Item]:
    kept: list[own Item] = []
    for item in items:
        if item.count > 0:
            kept.append(item)
    return kept
```

For `own list[Item]`, the loop takes the pointers. Passing an item to an `own` parameter still requires
that no other pointer to it remains.

A function that takes a `view list[Item]` also accepts a `list[own Item]`, as long as the items stay in the list. It can read
`items[0].count` and, with `mutable`, change it. To return the first item, write `return clone(items[0])`. The values of a
`view dict[str, Item]` work the same way.

Some functions need `view list[own Item]` instead: those that use the whole list, as in `items.sort()` or `f"{items}"`, and
those that change one item while another one has a name.

A function that takes a plain `list[Item]` may keep the list, so it does not accept a `list[own Item]`.

## Speed

Loops over numbers and objects gain most over Python. [Speed](../speed.md) has measurements, and how to repeat them.

- Each `str` that goes into a list or a set is copied. Group by integers where there are many repeated texts.
- `text[i]` counts characters from the start of the text, so walk a long text with `for ch in text:`.
- `view` before a list, and `own` for what is in it, save time in a loop over many objects.
- Python takes longer to get at a field of a Carnelian object than at one of its own. Let a function in Carnelian go through
  many objects, and give Python the result.

---

[The language: all pages](README.md)
