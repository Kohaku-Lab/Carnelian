# Types at the boundary

Public names become Rust items; names starting with `_` stay private. Rust supplies every argument, including
ones with defaults. A function with `raise` returns a `Result`: one declared error is the error type, and
several produce an enum such as `LoadPortError` for `load_port`. If a function returns
a `PathError` as its parent `AppError`, `PathError::try_from(error)` gives the `PathError`. For any other kind it gives the
`AppError` back.

## Calling a class from Rust

A class `Player` becomes two Rust types. `Player` is the data. `PlayerRef` is a pointer to it: a clone of the
pointer is the same player. `Player` in a `.crn` file means `PlayerRef` unless `view` or `own` stands before it.

Run `carnelian new team --lib` and `cd team`. Replace `src/team.crn` with:

```python
class Player:
    name: str
    hp: int = 100

    def hurt(mutable self, by: int):
        self.hp -= by


def join(mutable team: list[Player], player: Player):
    team.append(player)


def total(team: view list[Player]) -> int:
    return sum(player.hp for player in team)
```

Call it from `src/main.rs`:

```rust
use std::{cell::RefCell, rc::Rc};
use team::{join, total, PlayerRef};

fn main() {
    let ann = PlayerRef::new("Ann".to_owned(), 100);
    let team = Rc::new(RefCell::new(Vec::new()));
    join(&team, &ann);

    ann.hurt(30);
    assert_eq!(team.borrow()[0].borrow().hp, 70);
    println!("{}", total(&team.borrow()));
}
```

`cargo run` prints `70`. Methods are on the pointer and take `&self`, also those with `mutable self`. Read a field
with `ann.borrow().hp` and change it with `ann.borrow_mut().hp = 5`. Let go of the borrow before you call a function
that changes the same object: Rust stops a program that changes what is still borrowed.

`Player::new(...)` makes the data alone, and `PlayerRef::from(player)` or `player.into()` puts it behind a pointer.

A subclass has its parent as a field with the name of that class. For `class Dog(Animal)` read `dog.borrow().animal.name`,
and for a `Puppy` below it `puppy.borrow().dog.animal.name`.

Where a program gives a dog to something that takes an `Animal`, `AnimalRef` can lead to an object of any subclass:
`AnimalRef::from(dog.clone())` is the same dog, and `pet.borrow().name` reads what it has as an animal. `AnimalSelf` is
for an object that is an `Animal` and nothing below. Such a project needs the feature `own` of `carnelian-std`. If only
your Rust does this, write `any Animal` somewhere in the `.crn` files. Without either, both are ordinary classes.

## Shared, lent or handed over

| Parameter | `list[int]` | `list[Player]` | `Player` |
|---|---|---|---|
| `x: T`, `mutable x: T` | `&Rc<RefCell<Vec<i64>>>` | `&Rc<RefCell<Vec<PlayerRef>>>` | `&PlayerRef` |
| `x: view T` | `&[i64]` | `&[PlayerRef]` | `&Player` |
| `mutable x: view T` | `&mut Vec<i64>` | `&mut Vec<PlayerRef>` | `&mut Player` |
| `x: own T` | `Vec<i64>` | `Vec<PlayerRef>` | `Player` |

- Without `view` or `own`, a list, dict, set or object is shared. The function may keep it, and a change is visible to all that
  hold it.
- `view` lends it for the call. The function cannot keep it.
- `own` hands it over. As a result, `-> own list[Player]` gives a `Vec<PlayerRef>` and `-> list[Player]` an
  `Rc<RefCell<Vec<PlayerRef>>>`.
- Each word applies to the type right behind it. `list[own Player]` puts the data itself in the list, so
  `view list[own Player]` takes a `&[Player]` and `own list[own Player]` is a `Vec<Player>`.

The generated file writes `crn::Shared<T>` for `Rc<RefCell<T>>`. It is a short name for the same type.

With `view` and `own` in the signature, a function uses the types that Rust code usually has:

```python
class Reading:
    place: str
    degrees: float


def warmest(readings: view list[own Reading]) -> own list[str]:
    best = sorted(range(len(readings)), key=lambda i: readings[i].degrees, reverse=True)
    return [readings[i].place for i in best[:3]]
```

Rust sees `pub fn warmest(readings: &[Reading]) -> Vec<String>`.

Once a program has a `list[own Player]`, a field `own Player` or a parameter `view Player`, its functions take a plain
`player: Player` as `&dyn At<Player>`. Call them with `&ann` as before: `PlayerRef` is one of the types that this
accepts. In a Cargo project such a program needs `features = ["own"]` on `carnelian-std`; the build says so if it
is missing.

A `view list[Player]` stays `&[PlayerRef]` until a call in the program gives it a `list[own Player]`. That function then
takes `&[impl Cell<Player>]`, and with `mutable` a `&mut Vec<impl Cell<Player>>`. `Cell` is in `carnelian_std::own`, and
both `PlayerRef` and `Player` are such cells, so `&team.borrow()` and `&players` fit without a change.

## Errors

An error class is a struct with its fields, and has `std::error::Error`. `{error}` gives the text that `str(error)` gives, which is
empty for an error without a message. `{error:?}` begins with the name of the class, so use that where a line must not be empty.

## Traits and open types

A trait is a trait of Rust, and `[T]` is a type parameter:

```python
trait Discount:
    def reduced(self, price: float) -> float


struct Percent:
    part: float


struct Voucher:
    worth: float


implement Discount for Percent:
    def reduced(self, price: float) -> float:
        return price * (1 - self.part)


implement Discount for Voucher:
    def reduced(self, price: float) -> float:
        return max(price - self.worth, 0.0)


def best_price(price: float, discounts: list[any Discount]) -> float:
    return min([one.reduced(price) for one in discounts]) if discounts else price


def top[T](items: list[T], count: int, score: (T) -> float) -> list[T]:
    return sorted(items, key=lambda item: score(item), reverse=True)[:count]
```

Rust can call these functions, and implement `Discount` for types of its own:

```rust
pub trait Discount: std::fmt::Debug + 'static {
pub fn best_price(price: f64, discounts: &crn::Shared<Vec<std::rc::Rc<dyn Discount>>>) -> f64 {
pub fn top<T: Clone>(
    items: &crn::Shared<Vec<T>>,
    count: i64,
    score: &std::rc::Rc<dyn Fn(&T) -> f64>,
) -> crn::Shared<Vec<T>> {
```

## Every type

| Carnelian | In a field or a result | As a parameter |
|---|---|---|
| `int`, `float`, `bool` | `i64`, `f64`, `bool` | same |
| `u8`, `i32`, `f32` and other sized numbers | same width | same |
| `bigint` | `carnelian_std::bigint::BigInt` | `&BigInt` |
| `str` | `String` | `&str` |
| `bytes` | `Vec<u8>` | `&[u8]` |
| `list[T]` | `Rc<RefCell<Vec<T>>>` | a reference to that |
| `dict[K, V]`, `set[T]` | `Rc<RefCell<carnelian_std::Dict<K, V>>>`, `Rc<RefCell<carnelian_std::Set<T>>>` | a reference to that |
| `class` or `struct` `Player` | `PlayerRef` | `&PlayerRef` |
| `tuple[A, B]` | `(A, B)` | `&(A, B)`, or by value if it is small and all parts are numbers or `bool` |
| enum, union | the enum | a reference to it, or by value if no variant has fields |
| `T \| None` | `Option<T>` | `&Option<T>`, or by value for a number or `bool` |
| `any Shape` | `Rc<dyn Shape>` | `&Rc<dyn Shape>` |
| `(int) -> int` | `Rc<dyn Fn(i64) -> i64>` | a reference to that |
| `(mutable Player)` | `Rc<dyn Fn(&PlayerRef)>` | a reference to that |

`T` in this table is the type in the second column: `list[Player]` is an `Rc<RefCell<Vec<PlayerRef>>>`, and
`list[int] | None` an `Option<Rc<RefCell<Vec<i64>>>>`.

- `-> view Player` gives the same `PlayerRef` as `-> Player`, `-> list[view Player]` the same as `-> list[Player]`, and
  `-> view str` a `String`. `view` tells only Carnelian code that the result is read-only. An item of a
  `list[own Player]` has no `PlayerRef`, so it cannot be a `-> view Player`.
- An object with `next: Node | None` has a field of the type `Option<NodeRef>`.
- Both `Player` and `PlayerRef` have `new`. If all fields have defaults, both have `Default` as well.
- A number such as `Item.LIMIT` becomes `ItemRef::LIMIT`, and a list constant `Item.TAGS` the function `ItemRef::TAGS()`.
- A constant has capital letters: `limit = 3` becomes `LIMIT`. One with a list, a dict, a set or an object in it
  belongs to the thread that reads it first; another thread that reads it stops.
- Enums keep their variant names, and fields of a variant have names: `Way::Ship { address }`. A union such as
  `int | str` becomes the enum `IntOrStr`, shared by the project's modules. `type Id = int | str` names it `Id`.
  `type EventNo = distinct u64` creates a tuple struct.
- `*items: int` and `**options: int` take `&Rc<RefCell<Vec<i64>>>` and
  `&Rc<RefCell<carnelian_std::Dict<String, i64>>>` in declaration order.
- `Rc` stays on one thread. For work on several threads, let a function take and give plain values, `view` or `own`.
- Rust can convert a `Dict` or `Set` to and from the `indexmap` crate with the `indexmap` feature.

---

[For Rust: all pages](README.md)
