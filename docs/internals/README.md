# Inside the compiler

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../pictures/compiler-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="../pictures/compiler-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/compiler-dark.svg">
  <img src="../pictures/compiler-light.svg" width="100%" alt="The compiler in two levels. Outside, carnelian reads a program and the signatures of Rust crates and writes Rust, and cargo builds a program, a crate, a Python module or WebAssembly. Inside are six stages, syntax, check, steps, homes, form and backend, each with its parts, and the tables they look things up in.">
</picture>
</p>

Each stage is a module of `src/carnelian-rust/`, and one may use only those above it in the table
(`tests/compiler/layers.rs`). `lib.rs` lists all of them in that order, from the bottom to the top.

### One function

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../pictures/function-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="../pictures/function-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/function-dark.svg">
  <img src="../pictures/function-light.svg" width="100%" alt="The function heal as each stage hands it on: three lines, their types, sixteen steps, how each thing is held, a line of Rust for each step, and the same as a for loop of four lines. A text in the place of 5 ends with a message at the check, and a missing mutable at homes.">
</picture>
</p>

### What stands between the stages

<p>
<picture>
  <source media="(max-width: 600px) and (prefers-color-scheme: dark)" srcset="../pictures/data-tall-dark.svg">
  <source media="(max-width: 600px)" srcset="../pictures/data-tall-light.svg">
  <source media="(prefers-color-scheme: dark)" srcset="../pictures/data-dark.svg">
  <img src="../pictures/data-light.svg" width="100%" alt="What stands between the stages: the steps of a function, the places they name, the contract of each operation, and the kinds, which say how a thing goes to a step.">
</picture>
</p>

### All modules

| Module | Takes | Gives | It decides |
|---|---|---|---|
| `source` | the text of a file | lines, columns and spans | |
| `diagnostics` | a mistake | the message a user sees | |
| `syntax` | text | the syntax tree, and text again | what can be written |
| `stdlib` | a standard library path | the embedded Carnelian source | |
| `types` | | types, and the names of the built-in functions and methods | what fits where |
| `imports` | a Rust crate | its public functions, as signatures | which of them can be called |
| `contracts` | an operation | its row | what it does with its arguments, and its Rust |
| `program` | | a program whose names and types are settled | |
| `check` | the syntax tree | a program, or everything that is wrong | what each name and value means |
| `steps` | a function of a program | what it does, one thing after the other | the order |
| `homes` | steps | how each thing is had, or a word that does not hold | pointer, borrow or the thing itself |
| `layout` | a type and how it is had | the type in Rust | |
| `form` | steps and homes | a small tree of Rust | how the Rust reads |
| `backend` | that tree | Rust, the binding for Python and its stub | |
| `cargo` | a project | a build, with errors at the line of the `.crn` file | |
| `serve` | what an editor says | what is wrong with its open files | |
| `cli` | arguments | what the command says | |

`homes` runs twice. Behind the check it says which words of the program do not hold, and `form` asks it again how each thing is
had. Both times it works on the steps of the same program.

[How the language is decided](design.md) comes before all of them.

More about one of them: [parsing](parsing.md), [checking](checking.md), [steps](steps.md),
[homes, contracts and layout](homes.md), [form](form.md), [Rust crates](crates.md),
[the binding for Python](python.md), [cargo](cargo.md), [editors](editors.md), [testing](testing.md).

## The same parts in every stage

`syntax/tree`, `syntax/parser`, `syntax/writer`, `program`, `check`, `form/rust` and `backend/rust` are divided alike:

| Part | About |
|---|---|
| `declarations` | what stands at the left edge: functions, their parameters |
| `statements` | blocks and the lines in them |
| `values` | values, operators and calls |

A part is a file for as long as it has one subject, and a folder of the same name after that. The
files in it are named alike too: calls are in `values/calls` of the check and of `steps`. `steps` has no declarations.
`homes` and `form/plain` are divided by what they answer, because a step no longer has the shape of the program.

Two limits keep it that way, and one does not stand in for the other. A long file is hard to read. A
folder with many files is hard to search, however short they are; it hides which of them belong
together. `tests/compiler/style.rs` holds both numbers.

`check/cases`, `check/failing` and `check/near` are subjects of the check alone: the cases of a `match`, errors
and what catches them, and what other files offer. `check/special` has the methods that the language calls, with a
table of them. `check/declarations/shaped` turns a tree into a simpler one before anything is checked, and
`check/declarations/open` knows about open types and traits.

## Adding something to the language

A program that uses it comes first, in `tests/corpus/both/`, where Python and the Rust have to print the same.
`CARNELIAN_BLESS=1 cargo test` writes the expected files of the other corpora. Read them before you keep them. At the end,
The page in `docs/language/` says what a user can do. `docs/start/limits.md` and `docs/start/from-python.md` may have to change, too.

### An operation

`text.removeprefix("x")` is a new method. It goes through these files:

| File | What to write |
|---|---|
| `types/builtins/methods.rs` | the `Method`, and its name for each type that has it |
| `check/values/calls/forms/` | the types that it takes and gives |
| `contracts/builtins/` | its row: what it does with each argument, and its Rust |
| `form/rust/helpers/`, `backend/rust/helpers/` | only if the Rust is a helper |

Most methods are not known by their names anywhere else. The exceptions are those with a nicer form of their own, such as
`append` in a loop. `every_method_has_a_row` in `contracts/tests.rs` fails without the row; what the row says is only tested
by programs.

An operation that is no method is a `Does` in `steps/step/does.rs`. Its row stands in `homes/choosing/uses/operations.rs`, and the
compiler of Rust says when that is missing.

### A syntax

1. `docs/language/grammar.md`: the grammar test fails now.
2. `syntax/tree`, `syntax/parser`, `syntax/writer`, and `syntax/tree/walk` for what goes through a tree.
3. `program` and `check`, with a case in `tests/corpus/rejected/` for each new message.
4. `steps`: the steps in the order in which Python does them, with a program in `tests/corpus/steps/`.

Most syntax ends there, because it is made of steps that exist. `with` never reaches `program`: the check turns it into a
`try` with a `finally`. The call of an `__exit__` that asks how the block ended has the name `program::ON_EXIT` there, and
`steps` gives it `Make::Failed` and `Make::Exception` as arguments. Only a new kind of step goes on through `homes` and `form/plain`
([steps](steps.md#where-to-change-something)). The compiler of Rust names most of the matches that miss it. Look for `_ =>`
in `steps/below.rs`, `homes/flow/`, `homes/choosing/graph.rs` and `homes/choosing/uses/mod.rs` yourself.

### A nicer way to write something

The program does the same before and after, so `syntax` to `homes` stay as they are.

1. Look at the Rust with `CARNELIAN_PLAIN=all`. If that is wrong, a nicer way is not the repair.
2. Decide what proves that the new Rust is the same. A borrow that lasts longer needs an answer of `homes`, such as `quiet`
   for a loop. What only moves inside of finished lines can ask `form/inline/values/does.rs`.
3. Write it in a folder of `form/`, and give it a name and a place in `form/nicer.rs`.
4. Add a program where it applies, and one for each reason why it may not.
5. Leave it out by its name in `CARNELIAN_PLAIN`: the program prints the same.
