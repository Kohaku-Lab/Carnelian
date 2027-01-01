# What an object owns

A field marked [`own`](../language/sharing.md#to-hand-over) is used where it is, so every change is a change of the object. Here `Team` has
`lead: own Player` and `players: own list[own Player]`:

```py
team.players[0].hp = 5
team.players.append(Player("Eve"))
team.players.sort(key=lambda player: player.hp)
```

Such a list or dict has the methods of a `list` or `dict` of Python. It is a `MutableSequence` or `MutableMapping`, and
`list(team.players)` makes a real list, for `json.dumps` for example. A slice cannot be assigned. A set is still a copy.

**An object put there goes on as that place.** After `team.lead = ann`, changing `ann.hp` changes `team.lead.hp`. An object
has one such place: when it is in another one already, or something else holds it, Python raises `TypeError`, nothing has
changed, and `copy.copy(ann)` gives one that can go there.

**An `own` parameter takes the object away.** After `retire(ann)`, using `ann` raises `RuntimeError`. Call
`retire(copy.copy(ann))` to keep it.

**A name for a place ends when something moves there.** After `eve = team.players[2]`, removing the first player moves all behind
it. Using `eve` then raises `RuntimeError` with the line that moved it, while a plain Python list would go on. Look it up
again, as `team.players[1]`. Replacing, sorting and clearing end the names of what they move; appending and changing end none.

A function that may keep an object, such as `-> list[Player]` of its argument, needs one that stands alone. For a `list[own
Player]`, a function that only looks takes a list of Python as well, and until it returns nobody can change those objects.
A `mutable players: view list[own Player]` takes only the list of an object. A function that only looks at or changes a dict of
such objects takes only the dict of an object. Give a list, tuple or iterator of such objects, not another kind of
collection.

| In Carnelian | In Python |
|---|---|
| `int`, `u8`, other integer widths | `int`, checked against the declared range |
| `bigint` | `int` of any size |
| `float`, `f32` | `float` |
| `bool`, `str`, `bytes` | `bool`, `str`, `bytes` |
| `list`, `dict`, `tuple`, `set`, `None` | the corresponding Python values |
| `type Code = distinct str` | an ordinary string; no separate export needed |
| class | a class with defaults, keyword arguments, `==`, `repr` and `copy.copy` |
| enum | a class with a subclass for each variant |

An exported `__init__` controls construction. Methods like `__add__`, `__len__` and `__enter__` keep their Python
names. An enum variant with fields is constructed, as in `Delivery.Ship("Main St")`; a variant without fields is a
value, as in `Delivery.Pickup`. Python's `case Delivery.Ship(address):` unpacks it.

---

[For Python: all pages](README.md)
