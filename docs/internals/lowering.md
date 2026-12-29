# Lowering

`lower` decides what the language means in Rust, and `backend` only writes it down. The forms between
them are a small part of Rust, with the span of the `.crn` file on each line. The backend keeps those
spans for each line it writes (`Rust::origins`), so that an error of rustc can be shown where the
user wrote it.

## Helpers

A helper is Rust that the compiler adds to a file that needs it, in a module `crn` at its end. There
is no crate to depend on, and a file that was made stands alone after `eject`. The module keeps the
names of helpers apart from those of the user. Their source is in `backend/rust/helpers/sources/`,
with `{FILE}` where the name of the `.crn` file belongs. The one exception is
`carnelian-std`, for shared types and [optional services](cargo.md#optional-crates). A type that stood in each file
would be another one in each of them. A file with a dict or a set needs that crate.

## Dicts and sets

Rust has no dict that keeps the order of its keys, and the one of the crate `indexmap` moves all later entries when one is
taken out: to empty a dict of 100,000 texts from the front takes it 28 seconds. `carnelian_std::Dict`
(`src/carnelian-std/dict/slots.rs`) does what CPython does. The entries stand in a list, and a table finds the place for
a key. Taking one out leaves an empty slot. When there are more empty slots than entries, the entries move together, which
costs no more than what emptied the slots. The same dict is empty after 6 ms. To put in, to look up and to go through
take as long as with `indexmap`. `Set` is a dict without values.

The feature `indexmap` of the crate turns them into those of that crate, and back, for Rust that uses it. A program that
`carnelian run` starts gets the crate from the compiler, which carries its files (`build.rs`, `cargo/running/library.rs`).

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

`carnelian explain` lists the copies. `Lowerer::kept` (`lower/copies.rs`) is where nearly all of them are made, and it notes the value and the
reason; the few others call `note_because`. `lower/plan/told.rs` knows where a variable is used, for the reason alone. The test
`tests/compiler/explain.rs` looks for copies in the Rust of every program here and compares the lines, both ways.

A comprehension such as `[u for u in users if u.active]` would copy every user. The plan lets the list
hold references when

- its element is the item or a part of it,
- the list is only gone through, counted, sorted, sliced or indexed, and is never given away as a
  whole, and
- the list it comes from is not changed anywhere in the function.

Otherwise the items are copied once, where the list is built. The result is the same either way.

## Results that are lent

`-> view T` is part of what a function says, so whoever calls it never looks at its lines. `Checker::lent_by` (`check/views.rs`) works
out from the types which parameters the result may look at: `self`, and each that may have such a value in it. Both sides use that
`Lent`: the function for its lifetimes, which are only named where Rust does not find them itself, and the call for what has to stay.

Whether a returned value is really kept by somebody else is checked at the end of the function, when it is known which names change.

A call gives a value with `Rep::Ref`, `Rep::Slice` or `Rep::Inside`, so it is copied by the same rules as a field. A list of references
is another type than a list, so `lower/values/lent.rs` makes a list of its own of it, except where the items are only gone through,
counted or picked. A name for a result stays a reference when nothing that it looks at changes in the function
(`Views::looks` in `lower/plan/views.rs`).

A name that only ever means a part of what the function reads is a reference, too, even when it gets another part later.
`Kept::names` (`program/kept/`) finds these, and `Lowerer::means` writes their lines: `let mut best = item(&self.cards, 0);`, then
`best = card;`. The checker gives such a name a variable of its own. When it turns out that the name changes, the function is
checked again and the name means the place itself (`Checker::mean_places`).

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

A comprehension consumed by `sum`, `min`, `max` or `str.join` instead updates a running result inside the same
loop (`lower/values/collections/reductions.rs`). A filter skips both the element and the update. Integer sums use
an `i128` until the final range check; float sums keep the rounding correction. A tie keeps the first item. A float
comparison with no order stops only after every item has been evaluated. Keys that might fail or call functions,
and comparisons by user code, still get a separate pass over the completed list. `any` and `all` use a short-circuiting
iterator or a loop that can propagate failures.

A filter on a list returned by a call can move whole items into the result. When the left operand of list addition
is already owned and dead afterwards, the result can reuse its storage. Membership in a list literal uses a fixed array.
Comparisons and membership between numbers of the same storage type need no conversion, even above `i64::MAX`.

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

## Try

Rust has no `try`, and a block with a label does the same:

```rust
let failed = 'tried1: {
    let at = match find(&names, "tea") {
        Ok(value) => value,
        Err(error) => break 'tried1 Some(error),
    };
    None
};
if let Some(error) = failed { ... }
```

- Where the lines never come to their end, there always is an error, and no `Option`.
- An `except` for one error has its type; one for several has `Box<dyn Error + Send + Sync>`. Several `except`s make an
  `enum` in the block, so that each error finds its lines.
- `finally` is written once. What leaves early gives its result to a second block, `'left1`, and goes on behind the
  lines of `finally`. `break` and `continue` have those lines right before them instead, because they go to one of
  several places.
- Rust wants a label on every `break` out of a block that has one, so a loop gets a name then: `'loop1`.

## Match

A `match` of the language becomes one of Rust, case by case. Rust compares a `String` and a `Vec` only as `&str` and as a
slice, so the value is given as one: `match words.as_slice()`. A text deeper inside has no such form. It gets a name, and
a condition behind the pattern compares it.

What is only looked at is matched by reference. A small number in it is then a reference too, which `Plan::derefs`
knows. When the lines change what the value is in, the names get copies before that. They do too when another
case changes a part, and the lines of this one look at the whole: Rust lends all of it for that `match`.

Several values side by side stay where they are, as a tuple of references, and each is given in its own way.

`x = match ...:` has a value in each case; each `match` gives it by `let x = match ... { ... };`.

## Enums

A kind that holds the enum itself holds a `Box`, since Rust has to know how large it is. The box is only in the
pattern and where one is made; names in a case look past it.

## Traits and `any`

A `trait` is a trait of Rust. Behind `any` it is a `&dyn Shape` where it is looked at and a `Box<dyn Shape>` where it is
kept, and a list of these has to be copied like any other. So each trait has a second one beside it, `ShapeCopy`, that
every type with `Clone` has, and `Box<dyn Shape>` is `Clone` by it. Its method has the name of the trait in it,
`boxed_shape`, since a type may have several.

`any Ticket`, for a class, is a trait `AnyTicket` that the compiler makes, with the methods of the class and one for
each field that is read. Across files, the trait stands once in the file of the base class, and each file with a
subclass writes only `impl ...::AnyTicket for Sub`. Multi-file builds check all files before lowering (`Shared` in
`cargo/running/together.rs`) so base files emit `Any<Class>` whenever another file subclasses it or uses `any`.

`implement int:` needs a trait in Rust, `IntMethods`, and a call names it: `IntMethods::is_even(&n)`. So it cannot be
mistaken for a method that Rust has.

## Open types

Every `T` is `Clone` in Rust, because a value that is kept may have to be copied. `Ordered` is `PartialOrd`, `Equal` is
`PartialEq`, `Key` is `Eq + Hash`, and `Shown` a small trait among the helpers, since Rust writes `True` and `1.0` in
another way. A number that is written out is an `i32` for Rust when nothing says more, so a call says it: `last::<i64>(...)`.

A class with `__lt__` gets `PartialOrd`, by `is_less`, and by `is_at_most` when it has `__le__`. With an order it can stand where `Ordered` is asked for.

## Methods that the language calls

They get names that say what they do (`check/special/names.rs`), and a call uses those: `a.plus(&b)`. What Rust itself
asks for goes to them: `PartialEq` to `equals`, and `Display` to `text`.

`__hash__` becomes `hashed`, and `impl Hash` writes this number. `hash(x)` gives the number of Python for an `int` and for a
tuple. For a text it is the one of Rust, because that of Python is another one in each run.

## With

`check/declarations/shaped/held.rs` writes a `with` as a `try` with a `finally` before anything is checked. Words that no
program can write stand for its parts: `with.held` for the value, `with.entered` for what the name means, `with.left` for
the end. An `or raise` behind the value stands behind the end once more, and what is wrong with it is said once
(`Checker::only_new`).

What has no `__exit__` and cannot be copied ends by being dropped. When it has the trait `Write`, `crn::close` calls `flush`
before that, because a drop cannot say that something was not written. Behind the lines `Checker::closes` takes away every
name for the value, so that the next `with` can use them again. A name from outside of the block would come back, and is
refused if the program uses it again.

`open`, `read`, `write` and the lines of a file are calls like those of a crate (`RustName::OfFile`), so that arguments,
errors and changes are the matter of the same code. A loop over a file borrows it, and nobody else uses it meanwhile
(`Checker::held`).

## Functions that are values

A parameter that is only called is an `impl Fn(&T) -> U`, which Rust can call with a function as it stands. One that is
passed on is a `&dyn Fn(&T) -> U`, since a function that passes its own to itself would need a type for each time, and
so is one in a method that a trait has, too. Where a closure would only hand its arguments on, the
function is given by its name.

## Files that need each other

`ParseError` belongs to each file, so that a file needs no other one. A call of a function in another file turns the one of
that file into its own (`Lowerer::parses`).

`carnelian run` puts all files into one, with a module for each and one for each folder (`cargo/running/together.rs`), and
the paths by `super` fit there as they do in a project.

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

## What goes on without a copy

`lower/plan/uses.rs` finds the uses of a variable after which nothing needs its value, and the value is given away there
instead of being copied. Those are the last use in the function, the use in a line that leaves it, and in

```python
above = row
row = [above[0] + 1]
```

the use before a line that gives the name another value. Between the two nothing may leave the block: an `except` would find
the name empty.

A character that a loop goes through is a part of the text (`crn::chars`). It becomes a text of its own where something
keeps it. Where the loop changes the text or the name of the character, it is one from the start.
