# Steps

`steps` turns the lines of a function into what the function does, one thing after the other. The order in which things
happen is decided here and nowhere else.

| It knows | It does not know |
|---|---|
| the order of evaluation, and what runs on each way out | Rust |
| which slot is another name for the same object | whether a name can be a borrow |
| the words of the first line: `mutable`, `view`, `own` | whether they hold |

## What a step is

`steps/step.rs` has all of them. A `Body` is a list of slots and a list of lines. The variables of the function are the
first slots, with the same numbers. Every other value gets a slot of its own, and a step only names slots.

```python
def heal(mutable team: list[Player], i: int):
    team[i].hp += 1
```

```text
name t3 = team[i]
name old = t3.hp
make t4 = Int(1)
call t5 = Compute(Add)(old, t4)
put t3.hp = t5
```

| Step | What it does |
|---|---|
| `Make` | something new: a number, a text, a list, a closure |
| `Name` | lets a slot be what is at a place. It is the same object, not a copy |
| `Put` | lets a place be what is in a slot |
| `Call`, `Try` | one thing (`Does`), which may fail in a `Try` |
| `Choose`, `Open` | one of two ways, by a truth or by how a value is made |
| `Loop`, `Scope`, `Catch` | lines that something leaves |
| `Leave` | the only way out: behind a loop, to its next round, to the caller, to a `try`, or a stop |
| `Rust` | lines of a `rust:` block, as they were written |

A `Place` is a slot and the links from there: a field, a part of a tuple, an item, a key. The number or the key of a link
is a slot too, so a place does not change while something else is worked out.

A `Scope` has the lines `closes`, for `finally` and what is built on it. They stand there once. `form` writes them on every
way out, after the value that leaves was worked out.

## Easy to get wrong

- **`b = a` is a `Name`, never a copy.** Both slots are the same object. Whether `b` becomes a pointer or a reference is a
  question for [homes](homes.md).
- **An f-string writes each value before it works out the next.** `print(a, b)` works out both first.
- **`for` keeps what it goes through.** Giving the name another value in the loop does not change the loop.
- **`op=` is a read, an operation and a `Put`** to the same container under the same number. `form` may join them later.
- **A local function reads a name when it is called** if that name gets another value after the `def`. Such names are extra
  arguments (`closures/captures.rs`). Such a function cannot be passed on, and `homes` says so.
- **`LetGo`** ends a name for something that stands right inside of a list. `done.rs` adds it behind the last use, once all
  other steps are written.

Four operations are about who has a thing and not about the program: `HandsOver`, `Holds`, `Looks` and `LetGo`. They come
from the words of the program and from the signatures of crates.

## What has no steps

`steps` returns a `Missing` for each part that it cannot write. The function then becomes a `todo!` in Rust, which names
the part. A program in `tests/corpus/steps/` may have none.

## Where to change something

| To add | Change |
|---|---|
| a value | `values/`; `values/order.rs` if its parts are not worked out from left to right |
| a line | `statements/` |
| something that a loop goes through | `values/walks/` |
| an operation | `Does` in `step.rs`, and then [its row](homes.md#contracts) |
| a new kind of step | `step.rs`, `below.rs` for the lines and slots in it, `text.rs`, both walks of `homes`, `form/plain` |

`carnelian::steps_text` gives the steps as text. `tests/corpus/steps/NAME.txt` holds that of `NAME.crn`, so a change of the
order shows up there.
