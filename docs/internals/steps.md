# Steps

`steps` turns the lines of a function into what the function does, one thing after the other. The order in which things
happen is decided here and nowhere else.

| It knows | It does not know |
|---|---|
| the order of evaluation, and what runs on each way out | Rust |
| which slot is another name for the same object | whether a name can be a borrow |
| the words of the first line: `mutable`, `view`, `own` | whether they hold |

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../pictures/ir-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="../pictures/ir-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/ir-dark.svg">
  <img src="../pictures/ir-light.svg" width="100%" alt="The function heal as a program, as IR and as Rust, with ribbons between them. The line of the for loop becomes twelve steps and one line of Rust again, and one.hp += 5 becomes four steps and two lines.">
</picture>
</p>

## What a step is

`steps/step/line.rs` has all of them. A `Body` is a list of slots and a list of lines. The variables of the function are the
first slots, with the same numbers. Every other value gets a slot of its own, and a step only names slots.

```python
def heal(mutable team: list[Player], i: int):
    team[i].hp += 1
```

If `team[i].hp += 1` is on line 6 of `heal.crn`, the command prints:

```text
$ carnelian steps heal.crn heal
heal:
  6   name t3 = team[i]
      name old = t3.hp
      make t4 = Int(1)
      call t5 = Compute(Add)(old, t4)
      put t3.hp = t5
```

The number on the left changes with the source line. Use `Player.heal` for a method, or leave out the name to see all
function bodies in the file, including nested functions and lambdas. The listing is for people to read. Its format may
change, so don't parse it in a program.

| Step | What it does |
|---|---|
| `Make` | something new: a number, a text, a list, a closure |
| `Name` | lets a slot be what is at a place. It is the same object, not a copy |
| `Put` | lets a place be what is in a slot |
| `Call`, `Try` | one thing (`Does`), which may fail in a `Try` |
| `Choose`, `Open` | one of two ways, by a truth or by how a value is made |
| `Loop`, `Scope`, `Catch` | lines that something leaves |
| `Leave` | goes [somewhere else](#ways-out) |
| `Suspend` | gives an item of an iterator, and waits until somebody asks for the next one |
| `Together` | calls that run [at the same time](#at-the-same-time), one for each line |
| `Batch` | the same for each item of a comprehension |
| `Rust` | lines of a `rust:` block, as they were written |

In a comparison, `Make::Limit(Min)` and `Make::Limit(Max)` stand for the endpoints of the integer type of the slot.
For example, the upper bound of a `u64` does not fit in `Make::Int`, which holds an `i64`. A `usize` has a known
lower bound but its upper bound depends on the compilation target. A pattern uses `Case::Int`, not a comparison
operand, and keeps its literal value.

A `Place` is a slot and the links from there: a field, a part of a tuple, an item, a key. The number or the key of a link
is a slot too, so a place does not change while something else is worked out.

A `Scope` has the lines `closes`, for `finally`, for what is built on it, and for the end of an iterator that a loop goes
through (`values/walks/release.rs`). They stand there once, and run on every way out, after the value that leaves was worked
out. How often `form` writes them is [its own question](form.md#closing-a-scope-once).

## Ways out

A `Way` says where a `Leave` goes:

| `Way` | Goes | Runs `closes` |
|---|---|---|
| `Behind(n)`, `Again(n)` | behind a loop or a scope, or to the next round of a loop | yes |
| `Caller` | to the caller, with a value | yes |
| `Failed(exit)` | to a `try` or to the caller, with an error | yes |
| `Cancelled` | out of the function, past every `except` | yes |
| `Stop` | the program ends | no |
| `Never` | nowhere: these lines are not reached | no |

```mermaid
flowchart TD
    leave["Leave"] --> stops{"Stop?"}
    stops -->|yes| over["the program ends,<br/>nothing is closed"]
    stops -->|no| value["work out what<br/>goes along"]
    value --> closes["run the lines closes<br/>of the innermost scope"]
    closes --> own{"do they leave<br/>by themselves?"}
    own -->|yes| other["their way wins; an error<br/>keeps the earlier one"]
    own -->|no| more{"another scope<br/>on the way?"}
    more -->|yes| closes
    more -->|no| there["behind a loop, at an except,<br/>or at the caller"]
```

A scope can be left in three manners, and `__exit__(self, failed, error)` tells them apart:

| The block | `failed`, `error` |
|---|---|
| came to its end, or left by `return`, `break` or `continue`, or handled its error itself | `False`, `None` |
| left with an error | `True`, the error |
| was cancelled | `True`, `None` |

Nobody writes `Cancelled`. It can happen at a `Suspend`, when somebody closes the iterator, and at everything that waits,
when another call of a group fails. `Step::waits` says what waits: an `await`, a `Together` whose calls do, a `Batch` that
does. `Step::cancelled` gives the way out that such a step has beside the ones that stand there, and whoever follows all
ways through a function has to ask for it.

## At the same time

A `together` block becomes the steps of all arguments, one `Together` with a call in each line, and then the names for the
results. So nothing runs until every argument is there, and no name has a result before all of them have. Without `await` each
call but the last gets a thread, and the last runs on that of the caller.

A `Batch` has its `input` as a list that is complete before the first item is worked out. `params` are new slots for one
item, and `work` puts one result `into` the list. The results keep the order of the items.

`statements/cancel.rs` finds the functions that a group may cancel, directly or through others: `form` writes them a second
time.

## Iterators

A function with a `yield` gives an iterator when it is called, and its lines run when somebody asks. `Does::Iterate` is a
request to one:

| `Iteration` | Means |
|---|---|
| `Next`, `Default`, `Optional` | `next(g)`, which stops at the end; `next(g, x)`; the item or `None` |
| `Close` | `g.close()`, for every name of the iterator |
| `Release` | a loop needs it no more. It ends if nobody else has it |
| `Widen` | the same iterator, where more errors are allowed |

A `for` keeps the iterator as a `Walk`, asks with `Does::Next`, and stands in a `Scope` that releases it.

## Easy to get wrong

- **`b = a` is a `Name`, never a copy.** Both slots are the same object. Whether `b` becomes a pointer or a reference is a
  question for [homes](homes.md).
- **An f-string writes each value before it works out the next.** `print(a, b)` works out both first.
- **`for` keeps what it goes through.** Giving the name another value in the loop does not change the loop.
- **`op=` is a read, an operation and a `Put`** to the same container under the same number. `form` may join them later.
- **A local function reads a name when it is called** if the same binding can get another value on a path from creation
  to a call. `homes/captures` finds those paths in `Graph`. `closures/captures.rs` supplies the current values as extra
  arguments for direct calls. A stored function cannot take those arguments.
- **`LetGo`** ends a name for something that stands right inside of something else: a list, a dict, a field or an enum. `done.rs` adds it behind the last use, once all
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
| an operation | `Does` in `step/does.rs`, and then [its row](homes.md#contracts) |
| a new kind of step | `step/line.rs`, `below.rs` for the lines and slots in it and whether it can be cancelled, `text.rs`, `closures/renaming.rs`, `homes/flow/`, `homes/choosing/graph.rs`, `homes/choosing/uses/`, `homes/choosing/touching/`, `homes/lent/holding.rs`, `form/plain` |

`carnelian::steps_text` gives the steps as text. `tests/corpus/steps/NAME.txt` holds that of `NAME.crn`, so a change of the
order shows up there.
