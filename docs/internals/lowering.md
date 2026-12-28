# Lowering

`lower` decides what the language means in Rust, and `backend` only writes it down. The forms between
them are a small part of Rust, with the span of the `.crn` file on each line. The backend keeps those
spans for each line it writes (`Rust::origins`), so that an error of rustc can be shown where the
user wrote it.

## Helpers

A helper is Rust that the compiler adds to a file that needs it, in a module `crn` at its end. There
is no crate to depend on, and a file that was made stands alone after `eject`. The module keeps the
names of helpers apart from those of the user. Their source is in `backend/rust/helpers/sources/`,
with `{FILE}` where the name of the `.crn` file belongs. The one exception is `indexmap`, because Rust
has no dict that keeps its order: a file with a dict needs that crate.

## Arithmetic

Rust wraps around in a release build when a number does not fit, and the language promises to stop.
`(a + b) * 2` becomes `((crn::int(a) + b) * 2).at(3)`, in every build. `crn::int` begins a number that
turns into nothing once a step does not fit, and `at` gives the result or stops at line 3 of the
`.crn` file. The formula stays readable, however long it is. Floats need none of this.

A method call on a bare number needs its type, or Rust does not know which number it is:
`1_i64.cmp(&x)`.

## Order

Floats are compared with `partial_cmp`, for which `-0.0` and `0.0` are equal as they are in Python.
`total_cmp` would put one before the other. NaN has no order, and Python then gives a list in no order
at all; `crn::order` stops instead.

## Copies

`Rep` says how a value is held: a plain number, something new, a place that belongs to a name or an
object, or a reference. A parameter needs a reference and a field needs a value of its own, and `Rep`
knows what each costs. A copy is made only where something that belongs elsewhere has to be kept.

`lower/plan/` looks at the whole function first. It knows the last use of each variable, where the value
can be given away instead of copied.

A comprehension such as `[u for u in users if u.active]` would copy every user. The plan lets the list
hold references when

- its element is the item or a part of it,
- the list is only gone through, counted, sorted, sliced or indexed, and is never given away as a
  whole, and
- the list it comes from is not changed anywhere in the function.

Otherwise the items are copied once, where the list is built. The result is the same either way.

## None

`T | None` is an `Option`, and `Option<&T>` where it is only read. The check has put a value that is not `None` into
a node of its own (`ExprKind::Known`), so nothing here has to work out again what is known.

Where a condition asks for a variable, the lines behind it have a variable of the same name for the value:
`if let Some(age) = age { ... }`, or `let Some(age) = age else { ... };` where the asking block leaves
(`lower/statements/asked.rs`). That needs lines that look at nothing but the value and do not change it. Everywhere
else the value is taken out where it is used, with `unwrap`, which the check has shown to be safe.

## Changes

Rust lends something to one side only while it is changed. Where an argument looks at what the same call
changes, it gets a line and a name (`arg`) before the call. A loop that changes something in the list it
goes through, and does not look at that, goes through a copy.

`row = rows[i]` is a name for a place and makes no variable. Python stops there when the item is missing,
so the line stays as `let _ = crn::item(&rows, i, 3);`.

## Comprehensions

`x = [...]` becomes a `let` and a `for`, as people write Rust. Inside another value it becomes a block
`{ ... }` in its place, so that what stands before it is still done before it.

## Errors

A function that raises gives a `Result`, and `or raise` becomes `?`. With several errors the type is an
`enum` that belongs to the function, because its caller should be able to match on it. It is named
after the function, `LoadPortError`, or `LoadPortErrors` when a class has that name already. `From` turns
each error into it, and also a smaller `enum` where a call passes one on (`Lowerer::conversions`).

An error of the program has a field `cause` and a function `because`, which `or raise E(...)` calls:
`read(path).map_err(|cause| E::new(...).because(cause))?`. `source` gives the cause to whoever asks in
Rust.

`ParseError` is a helper, and a function may show it to others, so the file has `pub use
crn::ParseError`.

## Keys that do something

`sort` asks for a key as often as it compares. Python works out each key once, and in order. A key that
calls something is therefore worked out before, into a list of keys, and `crn::sort_by_keys` sorts by
that. It is a loop and no closure, so `or raise` works in it too.

## Texts that say what something is for

`"""..."""` on the first line becomes `///`, and rustdoc reads that as Markdown. It takes lines that stand deep
for Rust and runs them as a test, so these get a fence that says `text` (`backend/rust/docs.rs`).

## Names

`type` and `fn` are names like any other in the language and words of Rust; they become `r#type` and
`r#fn`. `self`, `super`, `crate` and `Self` cannot be written that way and get a `_` at the end. So do the
methods `new`, `clone` and `because`, which every struct or error has already.

## The last line

A `return` on the last line becomes the value of the block, as people write Rust. Lines after a
`return` are left out, because rustc warns about them.
