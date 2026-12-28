# Inside the compiler

A `.crn` file passes these stages. Each is a module of `src/carnelian-rust/`, and one may use only
those above it in this table (`tests/compiler/layers.rs`).

| Module | Takes | Gives |
|---|---|---|
| `source` | the text of a file | lines, columns and spans |
| `diagnostics` | a mistake | the message a user sees |
| `syntax` | text | the syntax tree, and text again |
| `types` | | types, and what fits where |
| `imports` | a Rust crate | its public functions, as signatures |
| `program` | | a program whose names and types are settled |
| `check` | the syntax tree | a program, or everything that is wrong |
| `lower` | a program | the forms the backends know |
| `backend` | forms | Rust, and the binding for Python |
| `cargo` | a project | a build, with errors at the line of the `.crn` file |
| `cli` | arguments | what the command says |

More about one of them: [parsing](parsing.md), [checking](checking.md), [lowering](lowering.md),
[testing](testing.md).

## The same three files in every stage

`syntax/tree`, `syntax/parser`, `syntax/writer`, `program`, `check`, `lower` and `backend/rust` are
divided alike:

| File | About |
|---|---|
| `declarations.rs` | what stands at the left edge: functions, their parameters |
| `statements.rs` | blocks and the lines in them |
| `values.rs` | values, operators and calls |

A file that grows past one subject is split by subject, as `check/calls.rs` is.

## Adding something to the language

1. Write a case in `tests/corpus/language/` and one in `tests/corpus/rejected/`.
2. Add it to `docs/language/grammar.md`; the grammar test now fails.
3. Follow it through the stages, in the file of the same name in each: tree, parser, writer,
   program, check, lower, backend. The compiler of Rust names each `match` that misses it.
4. `CARNELIAN_BLESS=1 cargo test` writes the expected files. Read them before you keep them.
5. Say in `docs/language/README.md` what a user can do now.
