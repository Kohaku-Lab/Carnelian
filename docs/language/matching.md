# Enums, match and unions

## Enums

An enum names the alternatives and the data each one carries.

```python
enum Delivery:
    Pickup
    Ship(address: str)
```

`Delivery.Pickup` is a value. `Delivery.Ship("12 Main St")` carries an address. Enums can also have methods,
constants and recursive variants. Equality compares the variant and its contents. Define `__lt__` to order enums.

An enum never changes. An object that it holds is shared as everywhere, and changes for all who have it. With `own`, as in
`Move(who: own Player)`, the player stands right in the enum: a `case` can read it, and changing it is an error. Write
`Move(who: Player)` for one that changes. Where two names for such an enum are both still used, as after `other = turn`,
the program may copy the player as well.

## Match

`match` takes the first case that fits. Cover every alternative. A guard (`if`) can fail, so give that case a fallback.

```python
def destination(delivery: Delivery) -> str:
    match delivery:
        case Delivery.Pickup:
            return "counter"
        case Delivery.Ship(address) if address == "":
            return "address needed"
        case Delivery.Ship(address):
            return address
```

| Pattern | Meaning |
|---|---|
| `0`, `True`, `None`, `"tea"`, `b"x"` | a literal value |
| `name`, `_` | bind a value or ignore it; a bare name is not a constant |
| `"north" \| "south" as direction` | either alternative, named `direction` |
| `("q", _) \| (_, 7)` | the first item is `"q"` or the second is `7` |
| `[first, *rest]` | a nonempty list |
| `(x, 0)` | a tuple; `match x, y:` checks two values together |
| `Delivery.Ship(address=place)` | bind a field by name; `Delivery.Ship()` ignores it |

Alternatives bind the same names with the same types. `case (b"a" | b"b", n):` binds `n` for either tag.
A bound name refers to the matched value. Changing a list through that name changes the original list.
A `match` can also return a value: write `return match delivery:` or `place = match delivery:` and put an
expression after each case, such as `case Delivery.Pickup: "counter"`.

## Unions

Use a union when the alternatives are already different types.

```python
type Id = int | str


def label(key: Id) -> str:
    match key:
        case int(n):
            return str(n + 1)
        case str(text):
            return text.upper()
```

`keys: list[Id] = [1, "tea"]` declares a mixed list. With `if isinstance(key, int):`, `key` is an integer in the
branch and a string in the `else`. Printing and equality use the contained value: `1` equals `1.0`, not `"1"`.

For a class in a union, `case Item(name, count):` binds the fields. `case Item():` tests the type and lets you use
the original variable as an `Item`. `case Item() as item:` also names the object. For an enum, use
`isinstance(delivery, Delivery.Ship)` to ask which variant it holds.

---

[The language: all pages](README.md)
