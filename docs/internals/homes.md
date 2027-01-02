# Homes

A `Player` that two names share is behind a pointer. One that nobody else can reach can be a plain struct, and a name that
only looks at it can be a reference. `homes` finds out which of these each slot of a function gets.

| It knows | It does not know |
|---|---|
| the steps, and every way through them | how the program was written |
| what each operation does with its arguments | what Rust looks like |
| what the functions that are called may do | why the program does it |

It does two jobs, with the same steps:

| Job | Entry | Says |
|---|---|---|
| checks the words of the program | `homes::check`, called after the check | a mistake where `mutable`, `view` or `own` does not hold, or where calls that run at the same time meet |
| decides where the program says nothing | `homes::homes`, called by `form` | the `Homes` of a function; never a mistake |

**What the program says holds. Where it says nothing, a guess must be proven. What cannot be proven is a pointer.** A wrong
guess prints a wrong result, while a pointer that was not needed only costs time.

`check` also leaves in the program what `form` has to know of all functions: which of them a group can cancel, which keep
their inputs in an iterator, which errors and callbacks can go to another thread, and which parameters lose what stands in
them (`Program::needs`, `causes`, `threaded`, `moved`).

## Contracts

`contracts` is the table that both jobs read. A row says what one operation does (`contracts/contract.rs`):

| Column | Question |
|---|---|
| `uses` | for each argument: does it look, change, keep, reuse or take? |
| `gives` | is the result new, or may others have it, or does it stand in an argument? |
| `moves` | which items have another place afterwards? |
| `shares` | are the things of an argument in something else, too? |
| `runs` | which methods of the program may run meanwhile, such as `__eq__`? |
| `borrows` | which arguments does the result of a crate look into? |
| `rust` | the Rust, with holes for the arguments |

| Rows for | Where |
|---|---|
| methods, functions and operators of the language | `contracts/builtins/` |
| every other `Does` | `homes/choosing/uses/operations.rs`; those of iterators, templates and function values are made in `contracts/contract.rs` |
| calls of a crate | made from the signature, `contracts/crates.rs` |
| functions of the program | none: their first line says it, and `contracts/inferred.rs` what they touch |

`Gives::Pointer` and `Gives::New` are easy to mix up. `team.pop()` gives a `Pointer`: the item leaves the list, but another
name may still have it. Only something that the operation itself makes is `New`.

`Contract::change` asks for `moves`. `Contract::of` is for what moves nothing, so every item stays where it is. A request to an
iterator is one of these, and `calls/giving.rs` knows that it changes the iterator. An empty
`runs` promises that no method of the program runs, and nothing checks that.

## Kinds

`Kind` says how a slot has its thing (`homes/held.rs`; other modules call it `Home`):

| `Kind` | Rust of a `Player` | Of a list of numbers |
|---|---|---|
| `Shared` | `PlayerRef` | `crn::Shared<Vec<i64>>` |
| `View(Pointer)` | `&PlayerRef` | `&crn::Shared<Vec<i64>>` |
| `View(Data)` | `&Player` | `&[i64]` |
| `Change(Data)` | `&mut Player` | `&mut Vec<i64>` |
| `Own` | `Player` | `Vec<i64>` |
| `Item` | a name for an `own Player` inside of a list, which the list knows of | |
| `Value` | what never changes, or is a handle itself: numbers, texts, tuples, enums, iterators | |

`layout` is the only place that turns a type and a kind into the text of a Rust type (`layout/types.rs`), and it also says
what that type can do (`layout/abilities.rs`). An object in a field or in a list is always `Shared` where nothing is said.
The types in the Rust signature of a function follow from its first line alone. Its lines can only add to what an open type
has to be: `'static` where an iterator keeps it, `Send` and `Sync` where it goes to another thread.

`Held` says how a slot goes to one step: a borrow, one more pointer, a copy of a value, or the thing itself. `Kind::held` is
the table for that. Its `None` means that this kind does not do here, and then a guess is given up.

## How a guess is made

```mermaid
flowchart TD
    slot["a slot"] --> word{"does the first line<br/>say how it is had?"}
    word -->|"view, own"| said["as it says"]
    word -->|no| value{"does it ever<br/>change?"}
    value -->|no| copy["Value"]
    value -->|yes| guess["guess what costs least:<br/>a borrow, or the thing itself"]
    guess --> ask{"does that hold in every<br/>step, on every way?"}
    ask -->|yes| keep["the guess stays"]
    ask -->|no| back["Shared: a pointer"]
    back -.->|"another guess may<br/>depend on it"| ask
```

`choosing/deciding/kinds.rs` begins with what costs least for each slot (`guesses/first.rs`) and asks for each guess whether it
holds. Those that do not go back to a pointer, or to a value of their own (`guesses/back.rs`). That can make another guess
wrong, so it asks again until nothing changes.

A name for something inside of another thing, such as `best = team[0]`, can be a reference when for its whole range:

- nothing touches what it leads to, by the types: two objects of one type may be the same one
- the variable that it comes from gets no other value
- no code runs that nobody can see here: a function value, a method of a trait, `rust:`, the first use of a lazy constant,
  an `await`, a `yield`

A name that changes what it leads to is an exclusive borrow: nothing else may use the whole thing meanwhile, by any of
the names on the way there. That is how `for one in team: one.hp += 1` goes through a `list[own Player]`. Where somebody
does use it, the name is an `Item`, and the list knows of it.

`u = t` for a parameter that is lent makes no slot of its own where neither name is ever something else: `steps` writes `t`
for both. Any other second name for one is refused, and so is `one = team[1]` where `one` was `team[0]`. A number, a text or
a pointer that stands in something lent is not lent itself.

The range goes from the borrow to the last use of all that depends on it, and around a loop if the next round needs it
(`borrowing.rs`, `ranges.rs`). Something new can be `Own` when no line wants a pointer to it.

`Homes` has more answers for `form`: `opened` (borrow once for these lines, or for a whole loop where that is safe), `quiet`
(does not change while this loop runs), `edits` (this write can share a borrow with that read) and `guests` (only lent, and
still knows of the names for its parts), and `in_enums` (stands right in an enum).

A list can stay `quiet` even when a loop changes fields of the objects in it. The list still holds the same handles
in the same order. `contracts/inferred.rs` lists the resolved names in `std.math` that touch nothing outside their
arguments. They may still stop. A call without a known effect, or a write to a slot of the list, prevents a shared
walk even if the length stays the same.

What stands right in an enum never changes, so a copy is as good as a borrow there, where a borrow does not last.
`lent/fixed.rs` refuses every change of such a thing, under every name.

## Whether the words hold

`flow/walk.rs` walks through the steps and keeps, for each slot, whose its value may be (`owners.rs`): a parameter, a constant of
the file, or somebody who only lent it. A change of something that the caller has needs `mutable` in the first line. What
closes a scope is followed for every way out, also for a `yield` or an `await` that is cancelled (`flow/leaving.rs`).
What stands right in a thing (`own`) is as much of its owner as what it points to: `Reach::inside` gives both alike.

A name for such a thing knows its place, so whoever moves things asks for names first. A function that is only lent
something cannot see those of its callers. `moves.rs` notes for each parameter what loses things that stand right in it,
also through further calls, and the caller asks before the call. It asks for any name in the argument, however deep:
which place will move is known only while the function runs.

The first variables of a function are its parameters, in their order: a summary names a parameter by that number, and
a caller its argument.

Two names can share a value without either object containing the other. `flow/state.rs` reports the type of
what could change. When a named value goes into an object or collection, `owners.rs` can keep the source of
that insertion alongside its owner and type. This is a hint for a copy, not part of equality or a reason to
accept or refuse the program. A file that imports a summary cannot use another file's offsets for this hint.

A `view list[Player]` that somebody calls with a `list[own Player]` takes both (`lent/cells/`). Its items are plain
borrows, so `fitting.rs` asks whether these would last, and whether a line needs to know what the items are. The call
then says which line that is.

What a call gives, keeps and changes is its `Summary`. The summaries of a file are worked out until nothing new is found, so
functions can call each other in a circle. They go to the files that import it. Whatever a method does may also happen where
the method above it is called (`calls/above.rs`).

`lent/` finds what must stay with its owner: a `view` that something would keep, and an item of a `list[own T]` that would be
in two places. It also refuses a call that surely gets one thing twice, lent and to change (`twice.rs`), and one that waits
with a `view` of what others can reach (`waiting.rs`). Where two names only may lead to one thing, the program stops at the
line that changes it. What stands right in an enum stays as it is (`fixed.rs`), and a sequence of a template stays with
the template (`views/sequences.rs`).

## Calls at the same time

`together/` looks at the calls of a `Together` and at the lines of a `Batch`:

| File | Question |
|---|---|
| `overlap.rs` | can two calls reach the same thing, and one of them changes it? By every name that may lead there |
| `mod.rs`, `batch.rs` | can the arguments, the result and what a closure has go to another thread? A pointer cannot |
| `callbacks.rs` | which stored functions go to another thread? A function that makes such a one is written twice |
| `causes.rs` | which errors hold something, maybe through their causes, that stays on one thread? |
| `contexts.rs` | which errors may meet while scopes are closed? The later one has to be able to keep the earlier one |

A class with a pointer has none that counts for several threads, so it is refused by its type. Of an `own` value the thing
itself goes over.

## Where to change something

| To | Change |
|---|---|
| say what an operation does | its row. `calls/giving.rs` reads from there whose the result may be |
| allow a borrow in more places | `choosing/borrowing.rs`, with a program for each way in which it could go wrong |
| change what a word means | `flow/` or `lent/`, with the message in `refused.rs` |
| say what may run at the same time | `together/`, with a program that is refused for each reason |
| add a kind | `held.rs`, `choosing/guesses/`, `layout/types.rs`, `layout/abilities.rs`, `form/plain/single/given.rs` |
