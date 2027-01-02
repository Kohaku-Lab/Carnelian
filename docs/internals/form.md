# Form

`form` turns steps and their homes into a small tree of Rust (`form/rust/`), and `backend` prints that tree. It works in two
passes: a plain way for each step, and then nicer ways that take its place.

| It knows | It does not know |
|---|---|
| how each slot is had, and what the row of an operation says | why a slot is had that way |
| the forms of Rust that the compiler writes | how the text is laid out; `rustfmt` and `backend` do that |

The backend decides nothing about the language. It writes a form as text, keeps the line of the `.crn` file for each line of
Rust, and adds the helpers that the forms name (`backend/rust/helpers/`).

## The plain way

`form/plain` writes a line for each step and a variable for each value. It has to be right without anything else.
`CARNELIAN_PLAIN=all` shows it. For `first.hp += 5`:

```rust
let old: i64 = first.borrow().hp;
let t16: i64 = 5;
let t17: i64 = (crn::int(old) + t16).at(8);
first.borrow_mut().hp = t17;
```

| Part | About |
|---|---|
| `flow` | steps with lines in them, and the ways out |
| `flow/closing` | scopes that are [closed once](#closing-a-scope-once) for all the ways out |
| `together` | calls [at the same time](#calls-at-the-same-time), and the cancellation of them |
| `single` | every other step; `given.rs` turns a `Held` into Rust |
| `single/template.rs` | fills the holes of a row, such as `{0}` or `{line}` |
| `single/operations` | the words in a row that depend on the types, such as `{compare}` or `{slice}` |
| `variables` | what each slot is called, where its `let` stands, whether it needs `mut` |

`form/words` writes what goes through a whole type: `str`, `repr`, equality, order, hash and truth.

What `plain` cannot write becomes a `todo!` for the whole function (`Plain::no_rust`).

### Closing a scope once

The closing lines of a scope stand once in the Rust, however many ways lead there. `flow/lines.rs` takes the first of these
that does:

| What closes, and how the body is left | Rust |
|---|---|
| a drop of something that runs nothing at its end | nothing. Rust drops it on every way out |
| one call that may fail; the body only gives a value or an error to the caller | `crn::closed(left, ...)` (`results.rs`) |
| anything; one way leads there | the value in a variable, the closing lines, the leaving (`single_close`) |
| anything; several ways | the body is a block with a label, whose value says which way was taken (`scopes.rs`) |

```rust
let left = 'close1: {
    for i in 0_i64..n {
        if !out.give(i).await {
            break 'close1 false;
        }
    }
    true
};
println!("end {}", name);
if !left {
    return Ok(());
}
```

The value of the block is a `bool`, an `Option` or a `Result` where two ways lead out of it (`Exits::shorten`), and an enum
`AfterN` where more do. A name of the body whose end can be noticed is declared before the block, so that it is still there
while the scope is closed. None of this has a name in `CARNELIAN_PLAIN`.

### Errors that meet

An error of the closing lines wins, and keeps the one that was under way. That is no cause. A cause is what the program says
(`because`, `source()` in Rust; only an error that gets one somewhere has a field for it), while the earlier errors stand in a field of their own, `__prior`, and `contexts()` goes
through them from the latest to the first.

- `crn::closed(left, close)` calls `close(failed, error)`. If that is well, `left` stays as it is.
- `crn::during(closing, earlier)` puts the history of one error into another.
- An `io::Error` has no fields for it, so `crn::io_failed` wraps it.

`needs.contexts` is set when some scope of the project can be left with an error and fail while it is closed. Without that the
fields and helpers are not written. The earlier errors stand behind an `Arc`. One that holds something of a single thread
is behind an `Rc`, and only its name and text go into the history of an error that crosses threads (`crn::Recorded`).

### Errors in the place of others

An error is a value, and one below another has all fields itself. Where a program raises a `PathError` as an `AppError`
(`Program.open_errors`), `AppError` has a field `below` with the whole `PathError`, behind the trait `AnyAppErrorKind`
(`backend/rust/errors/kinds.rs`). A value always has the type that the function names.

- `AppError::from(error)` copies the fields and keeps the error. A deeper one goes through each error between.
- `__whole` gives the error inside with the fields as they are now. The text, the methods and `__history` ask it first.
- `PathError::try_from(error)` finds it again. `sends_to_try` asks in the order of the `except`s, so the lines of each are
  written once.
- `homes/errors/` refuses a change of an error that something else has. Where a function keeps an error and raises it, and
  where an `except` changes one, is known for the whole project (`Ask::Changed`).
- All errors of a family stay on one thread if one does (`homes/together/causes.rs`), so a cause has the same pointer in all.

Without such a place none of this is written.

### What each class can do

A class has `Apart`, a copy with all that is in it, where the program copies anything and each of its fields can be copied.
That nothing copies this one is no reason to leave it out: Rust by hand may ask for it, and a file that is built alone does
not know the others. What cannot be copied is known for the modules of the library, too
(`cargo/running/together/families/asks.rs`). A class below another is written as text only where all of its fields can be.

### Calls at the same time

| File in `together/` | Writes |
|---|---|
| `threads.rs` | scoped threads behind a `crn::Gate`, which opens when all have started. They are joined in the order of the lines |
| `group.rs` | futures that the calling task polls until all have ended. The first failure asks the others to stop |
| `batch.rs`, `errors.rs` | `crn::workers`, or for a comprehension with `await` a future for each item; one error type for its calls |
| `cancel.rs` | the calls in a function that a group can cancel |
| `cleanup.rs`, `draining.rs` | which error leaves, when several fail while they are closed |

A function that a group can cancel is written twice. The second one, `__crn_wait_NAME`, asks after each wait whether it is
cancelled, gives an `Option` that is `None` then, and leaves an error of closing in `__crn_cleanup`. A future of a crate
cannot be asked, so it is dropped.

### Iterators

The body of a function with a `yield` is an `async` block in `carnelian_std::Iterating::new(place, ...)`. Rust makes the state
machine, and nothing runs it but `next`: there is no runtime. `out.give(item).await` puts the item down and pauses. It is `false`
when somebody closed the iterator, and the function then leaves by the way `Cancelled`.

All handles share one position. The last one that goes closes the iterator, and an error of that goes to standard error with
its place, because nobody can get it. A loop releases its handle itself, so there the error comes to the loop.

A loop over one iterator that needs no more than that is a `for` of Rust (`flow/closing/walks.rs`).

## The nicer ways

`form/nicer.rs` lists them and says in which order they run. Each can be left out with its name in `CARNELIAN_PLAIN`, with
commas between several.

| Name | What it writes | Decides by |
|---|---|---|
| `loops` | `for one in team.iter()`, `while let`, `collect` | `homes.quiet`, then the Rust |
| `updates` | one lookup for `d[k] += 1`, `push_str` | `homes.edits` |
| `inline` | a value where it is used, if it is used once | the Rust |
| `names` | no name that is there only for a while, `if let` for a `None` that is asked first | the Rust |
| `called` | a name that says what a value is, where the program gives it none | the Rust, and names of the program |
| `borrows` | one borrow for lines that read the same object | the Rust |
| `values` | no copy, block or conversion that says nothing | the Rust, and the types of names |
| `texts` | texts, numbers and what else says itself without a function of the program, inside of the template that says them | the Rust |
| `questions` | `?`, and no `drop` right before a `return` | the Rust |
| `cases` | `if` with `else`, `match` | the Rust |
| `sorts` | a sort in place | the operation |
| `last`, `labels` | no `return` at the end, no label on the innermost loop | the Rust |
| `constructors` | `Self { ... }` in a constructor that only fills fields | the program |

The ways that work on steps are chosen before `plain` writes, and `plain` asks for them (`Sources`, `Updates`). The others
change the finished lines. Some do both: `questions`, `sorts`, `cases`, `names` and `texts` also choose what `plain` or
`words` write in the first place. `questions` is off in a `__crn_wait_` function, where `?` would mean something else.

A nicer way may not change the order of what can be seen, how often it happens, or what stops first. `print` borrows
nothing and still cannot change places with another `print`. `inline/values/does.rs` answers that for a value: it does nothing,
only names things, looks, or acts. Whether Rust that a row wrote changes anything is known from the rows
(`contracts/builtins/quiet.rs`). For what `form` writes itself there is a short list, and every other call acts.

Values move twice. The steps in between know lines by their shape, so at first only what they can still read moves
(`When::Early`). Once every line has its shape, the rest follows (`When::Late`): pointers, texts of numbers, functions
that are kept. A value whose type nobody says goes only to a place that says it (`inline/places.rs`).

### Names for what has none

`plain` calls such a value `t17`, after its slot. `called` (`form/tidy/names/called/`) takes the first of these that nothing
behind it says:

| Name | Example |
|---|---|
| its role | `left` and `right` of an `assert`, the `keys` of a sort, `error` |
| what it is | `name` for `user.name`, `names` for a list of those, `size` for `size(items)`, `user` for `User(...)` |
| where it goes | the field or the parameter of the program |
| what it is a part of | `gate_width` for `gate.width` |
| one of these with `other_` | `other_width` |

A value of which none of this is known is called by its type: `text`, `items`, `holds`, `value`. No name is made with a
number, and a variable of the program never loses its own. Only names change here, so `CARNELIAN_PLAIN=called` gives the
same lines with `t17`.

## Where to change something

| To | Change |
|---|---|
| change the Rust of one operation | the `rust` of its row; no code in `form` |
| add a word for a row | `plain/single/operations/` |
| write a form of Rust that is not there yet | `rust/`, `rust/values/parts.rs`, `inline/values/does.rs`, `backend/rust/` |
| add a helper | `rust/helpers/`, `backend/rust/helpers/table.rs` and its Rust in `sources/` |
| change how a scope is closed | `plain/flow/closing/`, with a program for each way out of it |
| add a nicer way | a folder in `form/`, a name in `nicer.rs`; [an example](README.md#a-nicer-way-to-write-something) |

Two more things are made here for a whole file. `declarations/` writes classes, traits, constants and error types, whose
pointers come from `layout`. `detached.rs` makes the copies of functions that run without the lock of
Python ([the binding](python.md#the-lock-of-python)).

## Classes with others below them

The data of `Dog` has that of `Animal` as a field, and `layout::field_path` is the way to each inherited one. That is all
if no file has a dog where an animal is named. Otherwise `Animal` is in `Program.parents`, and has two handles:

- `AnimalSelf`, a `crn::Ref<Animal>`, is for an object of this very class. The bodies of the methods stand on it.
- `AnimalRef`, a `crn::Kin<dyn AnyAnimalKind, Animal>`, points to the same cell, whatever is in it. Its methods ask the
  object, and `borrow` gives the part that is an `Animal`. `self` becomes such a handle in a method that hands it on.

What every family does alike is in `carnelian-std` (`own/kin`), and a file only lists what is its own:

- `family!` stands behind a class with others below it. It has the methods that every kind of the class does.
- `kind!` stands behind each class of a family. It names those above, the field that leads to each of them, and what
  the program asks of the objects: to be shown, compared, copied or written. A leaf has only its exact handle.
- `crn::kin::is`, `of`, `equal` and the like ask any handle. A constant or a method of the class itself is listed
  only if some file reads it through an object.

If one class of a family has parts of its own, all of them have cells that know the names for parts (`Program.rooted`), so
that one kind of pointer fits all. A function that takes an `Animal` wherever it stands is given `&dyn At<Animal>`.
`At::whole` says whether a handle is behind that. Where a step depends on the class, it is written for both cases
(`single/calls/classes.rs`), since what stands right in something is always of the very class.
