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

An enum value never changes. An object in it is shared, so a change of that object is visible everywhere.

With `own`, as in `Move(who: own Player)`, the enum holds the player itself instead of a pointer. A `case` can read that player,
but not change it. Write `Move(who: Player)` for a player that changes. If two names for such an enum are both used later, as
after `other = turn`, the program may copy the player, too.

## Match

`match` takes the first case that fits. Cover every alternative. A case with a guard (`if`) may not fit, so another case has to cover the rest.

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
| `Point(x=a, y=2)` | take `x` as `a` when `y` equals `2` |
| `Box(point=Point(a, b))` | bind the two fields of a nested object in declaration order |

An integer pattern compares the value, even for `bigint` or a literal beyond 64 bits. For example, `case 0x10:`
and `case 16:` match the same integer. A single `case 0:` still needs a case for the other integers.

Alternatives bind the same names with the same types. `case (b"a" | b"b", n):` binds `n` for either tag.
A bound name refers to the matched value. Changing a list through that name changes the original list.
A `match` can also return a value: write `return match delivery:` or `place = match delivery:` and put an
expression after each case, such as `case Delivery.Pickup: "counter"`.

## Class patterns

`case Point(a, b)` uses the fields in declaration order, even if `__init__` takes its arguments in a different
order. Name the fields you want to skip the rest: `case Point(y=b)`. Positions come before named fields.
`case Point() as p` names the whole object. These rules also apply to a class in a union.

A class pattern accepts subclasses. Inside `case Dog()`, a subject declared as `Animal` can use the fields
of `Dog`, including in a guard. To cover every `Animal`, include `case Animal()` or `case _:`.
A pattern with just names and wildcards for its fields covers the class; a field test or a guard may fail.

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
