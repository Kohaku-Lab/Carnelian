# Collections

## Lists and tuples

```python
def ends(values: list[int]) -> tuple[int, int]:
    first, *middle, last = values
    return first, last
```

`low, high = ends([2, 5, 9])` unpacks the returned tuple. Inside `ends`, `middle` is `[5]`.
The right side is evaluated before assignment, so `xs[i], xs[j] = xs[j], xs[i]` swaps two items.
`key, value = line.split("=")` takes exactly two items. The same rule applies to `for key, value in rows:`.
A starred name collects the remaining items in a new list. A wrong item count stops the program before assignment.

A tuple holds one to eight values, each with its own type. `pair[0]` selects a fixed position. A tuple is immutable.
`pair + (3,)` joins tuples. A slice such as `pair[::-1]` keeps the types of the selected positions. Its bounds and step must be constant integers so the compiler can determine those positions. The result must also have one to eight values.

When an operation reads a sequence once, a tuple works like a list literal with the same items. The items must have a common type. This applies to membership (`cmd in ("open", "done")`), loops, comprehensions, `zip`, `enumerate`, `reversed`, `map`, `filter`, and built-ins such as `sum`, `sorted`, `join`, `extend` and `dict.fromkeys`. Both sides of a membership test are evaluated in order, including every tuple item, before comparisons start. Comparisons stop at the first match.

`xs.extend(items)`, `seen.update(items)` for a set, `Counter(items)` and `Deque(items)` read any iterable with compatible items. A dict supplies its keys, except that `Counter` and `Counter.update` read it as a table of counts. A text supplies characters; bytes supply integers. Extending a list with itself appends the items it had when the call began.

`n in range(start, stop, step)` tests bounds and step alignment without visiting the range. `reversed` can read a list, tuple, text, bytes, dict or stepped range backwards. Dict keys follow reverse insertion order. For a set or a one-way iterator, write `reversed(list(items))` to save the items first. Membership in an iterator consumes it through the first match or to the end.

A text slice such as `text[start:end]` counts Unicode characters, not bytes. A combining mark
counts separately. When a loop repeatedly slices the same fixed text, Carnelian can check once
whether it is ASCII. ASCII needs no index. For other text, the first slice builds a table of byte
positions, one `usize` per character (8 bytes on a 64-bit machine). `carnelian explain` points
to loops that can build this table. A loop that never takes the slice does not build it.

A tuple is not a list. Pass `list(t)` to a function that asks for `list[T]` or `view list[T]`.
`len(pair)` counts the fields. A tuple expression still evaluates each field once in source order.
When the number of items is known only at run time, keep them in a list.

`len(range(8, 1, -2))` is `4`. Carnelian computes the count without walking or storing the range.
An empty range gives zero. A zero step or a length that does not fit the project's `int` stops the
program; a literal zero step is rejected by `check`. With `int = "bigint"`, even the length can exceed
64 bits. For a Rust collection with its own length method, write `q.len()`.

Lists and tuples compare from left to right. The first difference decides: `[1, 9] < [2, 0]`.
If one list is a prefix of the other, the shorter comes first: `[1] < [1, 9]`.

| List operation | Effect |
|---|---|
| `xs[0]`, `xs[-1]` | first or last item; a missing item stops the program |
| `xs[1:3]`, `xs[:-1]`, `xs[::2]` | a new list; slice bounds are clipped and the step must be nonzero |
| `xs[1:3] = ys`, `del xs[1:3]` | replace or delete a slice |
| `[0, *xs, 10]`, `xs + ys`, `xs * 2` | build a new list |
| `xs.copy()`, `xs[:]` | copy the outer list |
| `xs += ys`, `append`, `extend`, `insert`, `pop`, `remove`, `clear`, `reverse` | change the list |
| `len(xs)`, `xs.index(x)`, `xs.count(x)` | length, first position or number of occurrences |

## Dicts

```python
def positions(words: list[str]) -> dict[str, list[int]]:
    found: dict[str, list[int]] = {}
    for i, word in enumerate(words):
        found.setdefault(word, []).append(i)
    return found
```

`positions(["tea", "milk", "tea"])` gives `{"tea": [0, 2], "milk": [1]}`. Keys keep their insertion order.

- `key in d` tests for a key. `d[key]` stops if it is absent. `d.get(key)` returns `None` instead;
  `d.get(key, 0)` supplies a default. `setdefault` also stores the default when the key is missing.
  After `row = d.setdefault(key, [])`, `row.append(1)` changes the list in `d`.
- `d[key] = value`, `d[key] += 1`, `d.update(other)` and `d |= other` change entries. `d.popitem()`, `del d[key]` and
  `d.clear()` remove entries.
- `d.pop(key)` removes the entry and returns its value, or stops if the key is missing. `d.pop(key, default)` returns the
  default instead, which is worked out first in any case. `d.pop(key, None)` returns `None` for a missing key. A key with
  `None` as its value is removed, too.
- `dict(pairs)` takes anything that gives a key and a value at each step, such as `d.items()`, `enumerate(names)`
  or `zip(names, counts)`. `dict((n, n * n) for n in xs)` maps numbers to their squares.
  The last value for a key wins without moving it. Both `dict([[1, 2]])` and `d.update([[1, 2]])` unpack
  each list at run time and stop if it does not have exactly two items. Python also accepts `dict([["a", 1]])`,
  but a Carnelian list needs one item type. Write `dict([("a", 1)])` for a key and value of different types.
- `dict.fromkeys(keys, value)` uses one value for all the keys, in first-seen order. Without `value`,
  each key gets `None`. `dict.fromkeys(keys, [])` shares a single list. For a separate list per key,
  write `{key: [] for key in keys}` with the item type on the dictionary.
- `dict(d)` and `d.copy()` copy the outer dict. `{**d, "tea": 3}` and `d | other` also make new dicts.
- Iterate over keys, `d.items()` or `d.values()`. In `for key, n in d.items():`, `d[key] = n + 1` updates
  the current entry. To remove a key and keep iterating, loop over `list(d)` instead.

## Sets

`set(["tea", "tea", "milk"])` keeps one of each item. Set items follow the same rules as dict keys.

| Expression | Method | Meaning |
|---|---|---|
| `a \| b` | `a.union(b)` | all items in either set |
| `a & b` | `a.intersection(b)` | items in both |
| `a - b` | `a.difference(b)` | items in `a` but not `b` |
| `a ^ b` | `a.symmetric_difference(b)` | items in exactly one |
| `a <= b`, `a >= b` | `issubset`, `issuperset` | inclusion; use `<` or `>` for strict inclusion |

`a.isdisjoint(b)` tests for no common items. `copy()` makes a new set. Use `add`, `discard`, `remove`, `pop`,
`update`, `intersection_update`, `difference_update`, `symmetric_difference_update` and `clear` to change a set.
`discard` ignores a missing item; `remove` stops if it is missing.

## Equality, order and keys

| Type | `==` | Sorting, `min`, `max` | Dict key or set item |
|---|---|---|---|
| `int`, `bigint`, `bool`, `str`, `bytes` | Yes | Yes | Yes |
| `float`, `f32` | Yes | Yes | No |
| Tuple | If every part can | If every part can | If every part can |
| List | If its items can | If its items can | No |
| Set | Yes | No; `<` means proper subset | No |
| Dict | If its values can | No | No |
| Class | By fields or `__eq__` | With `__lt__` | With [`__hash__`](objects.md#objects-as-keys) |
| Enum | By variant and contents | With `__lt__` | If all fields can be keys |
| `T \| None` | If `T` can | No | If `T` can be a key |
| `Date`, `DateTime`, `TimeDelta`, `Duration`, `Instant`, `Decimal`, `Uuid` | Yes | Yes | Yes |
| `Hash` | Algorithm and current digest | No | No |

Unlike Python, Carnelian rules out floating-point keys because NaN does not equal itself.
Sorting, `min` and `max` stop if a comparison reaches NaN. Two sets need not contain one another,
so use a key such as `key=lambda s: len(s)` to sort them.

## Comprehensions and sorting

```python
def biggest(rows: list[list[int]]) -> list[int]:
    positive = [x for row in rows for x in row if x > 0]
    return sorted(positive, reverse=True)[:3]
```

Read each `for` and `if` from left to right. Use braces for a set (`{len(w) for w in words}`) or a dict
(`{w: len(w) for w in words}`). `sum(xs, start=10)` adds the numbers in `xs` to 10. A starting value is
evaluated after the source and before its first item. `sum`, `min`, `max`, `any` and `all` also accept a generator expression:
`any(price < 100 for price in prices)`. `max(prices, default=0)` evaluates the default even for a nonempty list.

A generator expression is an `Iterator[T]`. Save it, pass it to a function or return it:

```python
def squares(n: int) -> Iterator[int]:
    return (i * i for i in range(n))


def show_squares():
    g = squares(4)
    h = g
    print(next(h))  # 0
    print(list(g))  # [1, 4, 9]
    print(list(h))  # []
```

The first `for` gets its source immediately. Each request runs the filters, inner loops and item expression
only until the next match. Replacing the source name does not replace the source, but appending to a list
can add items to the walk. Use `[i * i for i in range(n)]` to get all the values now.

For `g = (int(s) for s in rows)`, handle `ParseError` **when reading**: `list(g) or raise`.
The return type is `(Iterator[int] raise ParseError)`. Errors while getting the outer source belong to
construction. The same [iterator](iterators.md) rules apply to closing, sharing and borrowing.
`join`, `extend` and `update` can consume a generator directly. If a later item fails, earlier updates remain.

`sorted` returns a new list; `xs.sort()` changes `xs`. Both are stable and accept `key` and `reverse`, as in
`sorted(words, key=len)`, `sorted(words, key=str.lower)`, or `sorted(words, key=lambda word: len(word))`.
`min` and `max` also accept a key or several values.

`map(f, xs)` applies a function to each item. `filter(test, xs)` keeps matches and `filter(None, xs)` keeps
truthy items. Like `zip`, they process one item at a time. `list(...)` collects the results.

`zip(xs, ys)` ends at the shorter source. `zip(xs, ys, strict=True)` stops the program if one source
ends before the other. It checks only when asking for another row, so `break` does not check the rest.
Sources advance left to right. Finding a mismatch consumes the first item that has no partner.

---

[The language: all pages](README.md)
