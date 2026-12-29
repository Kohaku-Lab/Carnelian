# Inside the compiler

A `.crn` file passes these stages. Each is a module of `src/carnelian-rust/`, and one may use only
those above it in this table (`tests/compiler/layers.rs`).

| Module | Takes | Gives |
|---|---|---|
| `source` | the text of a file | lines, columns and spans |
| `diagnostics` | a mistake | the message a user sees |
| `syntax` | text | the syntax tree, and text again |
| `stdlib` | a standard library path | the embedded Carnelian source |
| `types` | | types, and what fits where |
| `imports` | a Rust crate | its public functions, as signatures |
| `program` | | a program whose names and types are settled |
| `check` | the syntax tree | a program, or everything that is wrong |
| `lower` | a program | the forms the backends know |
| `backend` | forms | Rust, and the binding for Python |
| `cargo` | a project | a build, with errors at the line of the `.crn` file |
| `serve` | what an editor says | what is wrong with its open files |
| `cli` | arguments | what the command says |

More about one of them: [parsing](parsing.md), [checking](checking.md), [sharing](sharing.md),
[lowering](lowering.md), [Rust crates](crates.md), [the binding for Python](python.md), [cargo](cargo.md),
[editors](editors.md), [testing](testing.md).

## The same parts in every stage

`syntax/tree`, `syntax/parser`, `syntax/writer`, `program`, `check`, `lower`, `lower/forms` and
`backend/rust` are divided alike:

| Part | About |
|---|---|
| `declarations` | what stands at the left edge: functions, their parameters |
| `statements` | blocks and the lines in them |
| `values` | values, operators and calls |

A part is a file for as long as it has one subject, and a folder of the same name after that. The
files in it are named alike in every stage too: calls are in `values/calls` of the check and of
`lower`. So the name of a thing in the language is enough to find it everywhere.

Two limits keep it that way, and one does not stand in for the other. A long file is hard to read. A
folder with many files is hard to search, however short they are; it hides which of them belong
together. `tests/compiler/style.rs` holds both numbers.

`check/cases`, `check/failing` and `check/near` are subjects of the check alone: the cases of a `match`, errors
and what catches them, and what other files offer. `check/special` has the methods that the language calls, with a
table of them. `check/declarations/shaped` turns a tree into a simpler one before anything is checked, and
`check/declarations/open` knows about open types and traits.

## Adding something to the language

1. Write a case in `tests/corpus/language/` and one in `tests/corpus/rejected/`.
2. Add it to `docs/language/grammar.md`; the grammar test now fails.
3. Follow it through the stages, in the part of the same name in each: tree, parser, writer,
   program, check, lower, backend. The compiler of Rust names each `match` that misses it.
4. `CARNELIAN_BLESS=1 cargo test` writes the expected files. Read them before you keep them.
5. Say in `docs/language/README.md` what a user can do now.
