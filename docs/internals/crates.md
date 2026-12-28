# Rust crates

`from rust.regex import Regex` needs the signatures of a crate. They come from rustdoc, which writes what it knows as
JSON. `imports` is the only module that knows this form.

| Step | Where |
|---|---|
| which version the project uses, by `cargo metadata` | `cargo/crates/metadata.rs` |
| what that version offers, by `cargo rustdoc` | `cargo/crates/docs.rs` |
| the JSON as signatures in the words of the language | `imports/` |
| names, types and calls | `check/crates/` |
| the call in Rust | `lower/values/calls/crates.rs` |

## Where the JSON comes from

rustdoc writes JSON only on a nightly, or when `RUSTC_BOOTSTRAP` is set. It is set for this one command, which builds
nothing that goes into a program. The form can change with each version of Rust. When it does, the import is refused
with a message, and nothing else of the language depends on it.

The first look at a crate takes some seconds, because its dependencies are checked. What rustdoc wrote stays in the
temporary folder, under the id of the crate, its features and the version of Carnelian. A crate that is a folder of the
user is looked at each time, and cargo does nothing when nothing changed.

A `build.rs` runs inside of a cargo that has locked its own target folder. The inner cargo gets a folder of its own, and
none of the variables that the outer one sets for its build.

In a `build.rs`, a crate that the project does not name is a mistake, because rustc would not find it. The command takes
the newest version instead, so that a file alone can use a crate. `carnelian run` writes the version and the
features that were looked at into the `Cargo.toml` of its small project.

## Paths

A crate shows many items under a path other than the one of the file they are in: `regex` takes all its types from
inner modules with `pub use ...::*`. So `imports/public.rs` walks through the modules from the root, follows each
`pub use`, and notes the paths a program can write. The shortest one is the path of the type. `regex::Regex` and
`regex::bytes::Regex` are two types, and the path tells them apart.

The Rust that is written names every item by its whole path. Nothing then depends on what else has that name.

## What is taken

`imports/shapes.rs` lists the types that the language has something for. A signature with any other type is kept with
the reason why it cannot be called, and the reason is said where somebody calls it. A signature is never guessed: when
it is read, rustc accepts the call.

Only methods that take `&self` are taken. So a value of a crate never changes, as far as the language can see, and is
treated like a `str`: two names for one value are never a problem, and [sharing](sharing.md) knows nothing of it.

## Values that look into others

A type with a lifetime, such as `Match<'h>`, must not outlive what it looks into. The lifetimes in the signature say
which arguments that are. The language has no word for it, so the check makes sure that the question never comes up:

- The value stays in a variable of the block where it was made. It cannot be in a list, in an object or in a result.
- What it looks into has a name, or is a part of a parameter that is only read.
- `Variable::looks_into` holds these variables. While the value is still used, or a loop goes through it, they cannot
  get another value on an inner line. In the same block they get another variable instead.
- `Variable::is_lent` keeps the lowering from giving such a variable away on its last use.

A type without `Clone` can be in no list and no result either, since both may need a copy.
