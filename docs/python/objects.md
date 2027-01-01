# What an object owns

A field marked [`own`](../language/sharing.md#hand-over-with-own) belongs to its object, and Python changes it in
place. Here `Team` has `lead: own Player` and `players: own list[own Player]`:

```py
team.players[0].hp = 5
team.players.append(Player("Eve"))
team.players.sort(key=lambda player: player.hp)
```

Such a list or dict has the methods of a `list` or `dict` of Python. It is a `MutableSequence` or `MutableMapping`, and
`list(team.players)` makes a real list, for `json.dumps` for example. A slice cannot be assigned. A set is still a copy.

**An object that you put there stays the same object.** After `team.lead = ann`, changing `ann.hp` changes `team.lead.hp`. An
object can be in one such place only. If it is in one already, or something else holds it, Python raises `TypeError` and
changes nothing. Put `copy.copy(ann)` there instead.

**An `own` parameter takes the object away.** After `retire(ann)`, using `ann` raises `RuntimeError`. Call
`retire(copy.copy(ann))` to keep it.

**A name for an item stops working when the item moves.** After `eve = team.players[2]`, removing the first player moves all
players behind it. Using `eve` then raises `RuntimeError`, and names the line that moved it. Look the player up again, as
`team.players[1]`. Replacing, sorting and clearing do the same to the items that they move. Appending an item or changing one
does not.

What a function accepts depends on what it does:

- One that may keep an object needs an object that is not inside another one.
- One that only reads a `list[own Player]` also accepts a list, a tuple or an iterator from Python. Until it returns, those
  objects cannot be changed.
- One with `mutable players: view list[own Player]` accepts only a list that belongs to an object, such as `team.players`.
- One that reads or changes a dict of such objects accepts only a dict that belongs to an object.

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
