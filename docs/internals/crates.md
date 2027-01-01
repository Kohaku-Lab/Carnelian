# Rust crates

`from rust.regex import Regex` needs the signatures of a crate. They come from rustdoc, which writes what it knows as
JSON. `imports` is the only module that knows this form.

| Step | Where |
|---|---|
| which version the project uses, by `cargo metadata` | `cargo/crates/metadata.rs` |
| what that version offers, by `cargo rustdoc` | `cargo/crates/docs.rs` |
| the JSON as signatures in the words of the language | `imports/rustdoc/` |
| what Rust brings along, read long ago | `imports/summary/` |
| names, types and calls | `check/crates/` |
| what the call does with each argument | `contracts/crates.rs` |
| the call as a step | `steps/values/crates.rs` |
| the call in Rust | `form/plain/single/crates/` |

## Waiting for calls

An `async fn` already describes the awaited value in its signature. For `impl Future`,
`imports/rustdoc/docs/futures.rs` reads the `Output` constraint. For a concrete named future
such as `tokio::time::Sleep`, it reads the `Future` implementation on that type. It checks the
trait path, not just the name. The result then follows the same type and error checks as a
synchronous call. The generated `.await` comes before `?` and before conversions of Rust values.
Async Rust signatures spell out lifetime arguments such as `ReadHalf<'_>`.

### Bounded streams of fallible calls

`iter(values)` snapshots a list of scalar items. Its `map` can return a direct call of a
named async function only when a `StreamExt::buffered` consumer requires futures. The checker
tracks that obligation through local names. A stream has one consumer in the block that created
it. The mapper may capture plain values and stable read-only Rust objects. A positive window
size is checked at construction; a literal zero is rejected during checking.

`Does::Deferred` prepares each argument when the mapper is called. Waiting starts inside the
returned future, not during setup. `TryStreamExt::try_collect` delivers results in order to the
annotated list or reports the first error in that order. A Rust stream can discard pending work
without polling it. A function that needs explicit cancellation cleanup, even through another
awaited function, must be awaited directly instead.

## Where the JSON comes from

Cargo merges the local, ancestor and user settings for `build.target`. `cargo/crates/platform.rs`
reads that setting once per project check unless the command specifies a target explicitly.
An unset target uses the host of the project's Rust
compiler. A single configured target also determines the subdirectory containing `doc/`.
`cargo metadata --filter-platform` resolves only the dependencies for that target, so an offline
check does not need downloads for unrelated platforms. A declaration query still uses `--no-deps`.
A multi-target build or a custom target specification needs an explicit single built-in target here.

Cargo's configuration and host queries and rustdoc's JSON use `RUSTC_BOOTSTRAP` for those commands only.
The form can change with each version of Rust. When it does, the import is refused with a message,
and nothing else of the language depends on it.

The first look at a crate takes some seconds, because its dependencies are checked. What rustdoc wrote stays in the
temporary folder, under the id of the crate, its features, the target and the version of Carnelian. A crate that is a folder of the
user is looked at each time, and cargo does nothing when nothing changed.

A `build.rs` runs inside of a cargo that has locked its own target folder. The inner cargo gets a folder of its own, and
none of the variables that the outer one sets for its build.

`Api::re_exports` finds the libraries behind public `use` declarations. `clap` exposes all of
`clap_builder`, while `reqwest` exposes individual types such as `http::StatusCode`. Cargo selects
the dependency of the exporting package. Only names exposed by that package enter its API, under
their public paths and aliases. When the error of a method has no such name, `docs/errors.rs`
reads implementations from the defining package without exposing the type. A concrete error
that implements `std::error::Error` can be handled with `or stop` without naming it in Rust.

A crate that the nearest `Cargo.toml` lists is looked into in the version it says there. In the folder that
`carnelian::build` compiles, a crate that is not listed is a mistake, because rustc would not find it. For any other
file the newest version is taken, so that a file alone can use a crate. `carnelian run` writes the version and the
features that were looked at into the `Cargo.toml` of its small project.

## The Rust of the project itself

`from rust.crate.model import Order` asks rustdoc about the project that the file is in, with
`--document-private-items`, because the file may use whatever is `pub(crate)`. That Rust names what the `.crn` files
declare, and those cannot be checked before the Rust is known. So the variable `CARNELIAN_LOOKS` is set for this one
command, and `carnelian::build` then writes **stand-ins** (`cargo/stand_ins.rs`): the names of the types, of the
variants and of the functions, without anything in them. That is enough, because rustdoc does not read what is in a
function. `Copy` is the one thing that has to be right, because rustc looks at the fields of a type that derives it.
rustc also compares each `impl` of a trait with the trait, so a file with one is compiled as it is when it takes nothing from
`rust.crate`. A stand-in has a mark in its documentation, so that a signature with one in it is refused, and not guessed.

The answer is kept, with a hash of all `.rs` files, of the stand-ins and of `Cargo.toml`. A change in a function of
a `.crn` file does not ask again. A change in the Rust does, which takes about as long as `cargo check`.

`check/near/own.rs` turns the types that hold only what the language knows into the `Exports` that another `.crn` file
would have. All that is known about classes of other files is then right for them. Their names begin with `crate::`
(`types::is_of_project`), which is how `layout` knows that they have no type for a pointer, such as `PlayerRef`. Any other type
goes the way of a crate.

## Paths

A crate shows many items under a path other than the one of the file they are in: `regex` takes all its types from
inner modules with `pub use ...::*`. So `imports/rustdoc/docs/seen.rs` walks through the modules from the root, follows each
`pub use`, and notes the paths a program can write. The shortest one is the path of the type. `regex::Regex` and
`regex::bytes::Regex` are two types, and the path tells them apart.

The Rust that is written names every item by its whole path. Nothing then depends on what else has that name.

## The standard library

rustdoc needs the source of what it describes, and most installations of Rust come without that of `std`. So the API of
`std`, `core` and `alloc` was read once, and `imports/summary/standard.txt` holds it: one line for each item, with the
signature or the reason why it cannot be called. Only what is stable is in it. Rust never takes that back, so the text is
right for every later version too, and lacks what came since.

`summary/writer.rs` and `summary/reader.rs` know its form, and a test reads back what was written.

## Text destinations and map conversions

`std::string::String` constructed with `new` or `with_capacity` is a Rust object. An argument of
`&mut String` changes it directly, including any changes made before an error. `str(body)` takes
an immutable snapshot. Other Rust functions returning `String` still return Carnelian text.

A named `Into<T>` parameter used only once as a direct input can also accept `dict[str, str]`
when rustdoc proves `From<String>` and `From<BTreeMap<String, V>>` for `T` and the bounds on
`V` admit `String`. The call copies the keys and values into a Rust map. The original dictionary
and all its aliases stay available.

## What is taken

`Shape` describes the Rust types Carnelian can represent. If it cannot represent a signature,
the compiler keeps the reason and reports it at the call site.

The survey tests a fixed set of 2,778 public functions and inherent methods, excluding trait
methods and macros. A function counts once if at least one generated Carnelian call passes the
checker and the resulting Rust passes `cargo check` with `RUSTFLAGS=-Dwarnings`. All **1,910**
accepted calls passed that check. Of the other 868, 552 had unsupported signatures, 27 belonged
to deprecated types, and 289 had no successful test input. That last group is not proof that
the functions are unusable.

The last two columns test whole programs. **Yes** means the introductory example or the small
application ran directly in Carnelian. Other entries name the alternative or the missing feature.
HTTP tests use a local server. The command-line examples use the requested flags, not positional
arguments in their place.

| Crate and version | Calls verified | Introductory example | Small application |
|---|---:|---|---|
| `chrono` 0.4.46 | 257/345 | Yes: UTC clock | Yes: weekly dates across New Year |
| `clap` 4.6.10 | 415/489 | Use the builder for named flags | Yes: search with a result limit |
| `csv` 1.4.0 | 103/130 | Yes: records from stdin | Yes: write totals by item |
| `itertools` 0.14.0 | 25/80 | Use `std.seq.interleave` | No `unique` method on lists |
| `ndarray` 0.16.1 | 72/300 | No two-dimensional `arr2` | No matrix column means |
| `rand` 0.9.5 | 13/28 | Use `std.random` for lists | Yes: draw without replacement |
| `rayon` 1.12.0 | 7/22 | No `par_iter` on lists | No parallel sum of row scores |
| `regex` 1.13.2 | 133/141 | Yes: capture a date | Yes: count server errors by client |
| `reqwest` 0.12.28 | 116/139 | Yes: fetch JSON | Yes: compare prices |
| `semver` 1.0.28 | 13/13 | Yes: match a requirement | Yes: choose the latest match |
| `serde_json` 1.0.157 | 72/112 | Yes: read nested fields | Yes: serialize an invoice |
| `tokio` 1.55.1 | 544/791 | No concurrent TCP echo with a writable buffer | Yes: merge and rename files |
| `url` 2.5.9 | 40/58 | Yes: match a parse error | Yes: resolve links on the same host |
| `uuid` 1.30.0 | 78/103 | Yes: generate a v4 ID | Yes: deduplicate IDs |
| `walkdir` 2.5.1 | 22/27 | Yes: traverse a directory | Yes: list text files recursively |
| **Total** | **1,910/2,778** | **9/15 direct** | **12/15 direct** |

These checks are separate from the call count. Each accepted case also passed rustc with warnings
as errors.

| Check | Verified | Limits in the sample |
|---|---:|---|
| Associated constants | 112/118 | Three deprecated constants or owners and three constants on `DateTime` |
| Unit structs as values | 13/15 | Two non-exhaustive clap formatters |
| Tuple struct construction | 6/8 | Both regex `NoExpand` types borrow their field |
| Tuple struct indexing | 6/8 | The same two borrowed fields |
| Omitted trailing type parameters | 11/11 | Tested in type annotations |
| Sorting with `Ord` | 42/42 | Tested on lists of the concrete types |

`check/crates/` turns a signature into a `Head`, as a function of the program has one. From there on arguments,
defaults and open types are the matter of the same code. The open types of a crate get a `~` before their names, so that
none of the program is meant.

## Traits

The check never works out what Rust would. It looks for a block that is written down: `impl Write for File`, or
`impl<W: Write> Write for BufWriter<W>`, whose question it asks again for `W`, eight times at most
(`Checker::has_rust_trait`). What it finds no block for does not have the trait, and the call is refused. So it may refuse a
call that Rust would take, and never the other way round.

An equality such as `Data<Elem = A>` names the trait that declares `Elem`, even if it is a parent of `Data`.
`check/crates/associated.rs` matches the implementation for the receiver first, then uses the types of the
arguments to solve the remaining equalities. For example, `Iterator<Item = B>` on `Once<i64>` fixes `B` to
`i64`. A conflicting type for `B` rejects the call.

A method comes from the type itself, then from a trait that it has, then from what it stands for by `Deref`. A method of a
trait is written with the whole path, `std::io::Write::write_all(&mut out, ...)`, so that no `use` is needed.

An open type may be told by the arguments, by the brackets, or by what is wanted. When only the result has it, the Rust
says it: `row.get::<_, i64>(0)`. When a trait is only there for a reference, as `Replacer` is for `&str`, the argument is
lent, but only when the type of the result does not depend on it.

## Values that change

A type can change when one of its methods takes `&mut self` (`Foreign::can_change`). Its values are then objects like those
of the program, behind a pointer when somebody else may have them ([homes](homes.md)), and the method is a change like
`append`. A type with only `&self` is
treated like a `str`: two names for one value are never a problem.

A lifetime-bearing Rust value such as `ReadBuf<'_>` is not a shared object. A `mutable` parameter of this type
is a mutable data view. Each nested call reborrows it, leaving the caller free to use the original loan again.
A closure that a crate calls for an owned Rust value returns the data itself, not the handle used in a
Carnelian collection.

A method may give `&mut T` of what it is called on (`Shape::is_part`). Nobody can tell from the signature whether that is
the whole value, as `Command::arg` gives it, or a part. So it never gets a name: `Checker::parts_stay` lets a line only call
its methods, and the change is noted for the variable that the line begins with.

A type without `Clone` has no second value. `Checker::hands_on` lets such a value be given away where its name is used for the
last time, and `hands_back` where a function ends with it. What a crate only lends, `&T` in a result, cannot change
until it was cloned.

For an `Option<T>` from a crate, a slot that owns the value holds the original `T`. A slot in shared storage
can instead hold an `Option` of a handle. A borrowed slice that becomes an owned list needs a single copy of
its elements. An iterator item containing a borrowed generic argument, such as `ViewRepr<&T>`, cannot be
materialized as the same type with an owned `T`.

## Byte buffers and asynchronous calls

A writable `[u8]` parameter receives the initialized part of `bytes::BytesMut`, not its capacity. A
`BufMut` parameter instead borrows the buffer itself, so `read_buf` can append to a nonempty buffer.
Both require writable storage; `bytes` remains immutable. An output retaining the exclusive byte loan
is rejected. A contiguous byte slice uses the normal bounds checks against the current length. A call
can borrow it directly; a saved slice that outlives a change owns its bytes.

The scheduler polls the original future, not an expression that converts its result. Only after a
successful wait does the compiler convert counts and tuple components into their Carnelian types.
Cancellation drops the pending I/O before the enclosing cleanup can touch its stream or buffer.
The two sides of a completed byte transfer do not retain each other. Each successful listener accept
also supplies an independent stream. Two names for the same stream still conflict.

## Values that look into others

A type with a lifetime, such as `Match<'h>`, must not outlive what it looks into. The lifetimes in the signature say
which arguments that are. The language has no word for it, so the check makes sure that the question never comes up:

- The value stays in a variable of the block where it was made. It cannot be in a list, in an object or in a result.
- What it looks into has a name, or is a part of a parameter that is only read.
- `Variable::looks_into` holds these variables. While the value is still used, or a loop goes through it, they cannot
  get another value on an inner line. In the same block they get another variable instead.
- `Variable::is_lent` marks each of them, so that a name for one gets no other value while something looks into it
  (`Checker::no_longer_lent`).
- What a loop goes through does not change until the loop is over. `homes/state.rs` finds that on the steps (`check_walk`).
  When an iterator changes what it comes from, as the rows of a statement do, nothing else uses that while the loop goes on
  (`Checker::held`).
