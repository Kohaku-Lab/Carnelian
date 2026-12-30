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
| `single` | every other step; `given.rs` turns a `Held` into Rust |
| `single/template.rs` | fills the holes of a row, such as `{0}` or `{line}` |
| `single/operations` | the words in a row that depend on the types, such as `{compare}` or `{slice}` |
| `variables` | what each slot is called, where its `let` stands, whether it needs `mut` |

`form/words` writes what goes through a whole type: `str`, `repr`, equality, order, hash and truth.

What `plain` cannot write becomes a `todo!` for the whole function (`Plain::no_rust`).

## The nicer ways

`form/nicer.rs` lists them and says in which order they run. Each can be left out with its name in `CARNELIAN_PLAIN`, with
commas between several.

| Name | What it writes | Decides by |
|---|---|---|
| `loops` | `for one in team.iter()`, `while let`, `collect` | `homes.quiet`, then the Rust |
| `updates` | one lookup for `d[k] += 1`, `push_str` | `homes.edits` |
| `inline` | a value where it is used, if it is used once | the Rust |
| `questions` | `?`, and no `drop` right before a `return` | the Rust |
| `cases` | `if` with `else`, `match` | the Rust |
| `sorts` | a sort in place | the operation |
| `last`, `labels` | no `return` at the end, no label on the innermost loop | the Rust |
| `constructors` | `Self { ... }` in a constructor that only fills fields | the program |

The ways that work on steps are chosen before `plain` writes, and `plain` asks for them (`Sources`, `Updates`). The others
change the finished lines.

A nicer way may not change the order of what can be seen, how often it happens, or what stops first. `print` borrows
nothing and still cannot change places with another `print`. `inline/does.rs` answers that for a value: it does nothing,
only names things, looks, or acts. Whether Rust that a row wrote changes anything is known from the rows
(`contracts/builtins/quiet.rs`). For what `form` writes itself there is a short list, and every other call acts.

## Where to change something

| To | Change |
|---|---|
| change the Rust of one operation | the `rust` of its row; no code in `form` |
| add a word for a row | `plain/single/operations/` |
| write a form of Rust that is not there yet | `rust/`, `rust/values/parts.rs`, `inline/does.rs`, `backend/rust/` |
| add a helper | `rust/helpers.rs`, `rust/names.rs`, `backend/rust/helpers/table.rs` and its Rust in `sources/` |
| add a nicer way | a folder in `form/`, a name in `nicer.rs`; [an example](README.md#a-nicer-way-to-write-something) |

Two more things are made here for a whole file. `declarations/` writes classes, traits, constants and error types, whose
pointers come from `layout`. `detached.rs` makes the copies of functions that run without the lock of
Python ([the binding](python.md#the-lock-of-python)).
