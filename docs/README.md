# Documentation

Carnelian is early. These pages describe what works today.

## Start

| | |
|---|---|
| [Install](start/install.md) | build it from source, and check that it works |
| [Your first program](start/first-program.md) | from one file to a project with tests |
| [Coming from Python](start/from-python.md) | what differs, and what does not compile |
| [Limits](start/limits.md) | what it cannot do yet, and what to do instead |

## I want to…

```mermaid
flowchart LR
    you(["I have…"]) --> new["nothing yet"]
    you --> py["a Python project"]
    you --> rs["a Rust project"]
    you --> err["a call that is refused"]
    new --> first["Your first program"]
    py --> python["For Python"]
    rs --> cargo["In a Cargo project"]
    err --> stuck["When a crate does not fit,<br/>or Limits"]
```

| | |
|---|---|
| look up how the language works | [The language](language/README.md) |
| pass functions, or write one function for many types | [Functions, types and what they share](language/abstractions.md) |
| speed up a Python project | [For Python](python/README.md) |
| add a module to a Rust project | [In a Cargo project](rust/cargo-project.md) |
| call Carnelian from Node.js, a browser or C | [Other languages](rust/other-languages.md) |
| call a Rust crate | [Rust crates](rust/crates.md), and [when a crate does not fit](rust/when-stuck.md) |
| read JSON, call a web API or use SQLite | [The standard library](library/README.md) |
| let an AI write Carnelian | [For AI agents](agents.md), one page for it to read |
| see whole programs | [Examples](../examples/README.md) |
| know the exact syntax | [Grammar](language/grammar.md) |
| change the compiler | [Contributing](../CONTRIBUTING.md), then [inside the compiler](internals/README.md) |

## Commands

| Command | What it does |
|---|---|
| `carnelian run FILE.crn` | runs the `main()` of a file, with the arguments after it; `--release` makes it fast |
| `carnelian check FILE.crn` | says what is wrong, without running it |
| `carnelian new NAME` | starts a project: `--lib` for a Rust library, `--python` for a Python package |
| `carnelian build FILE.crn` | shows the Rust, or writes it with `-o` |
| `carnelian format FILE.crn` | formats a file as Black does for Python; `--check` only says which files would change |
| `carnelian explain FILE.crn` | says what a program copies, where, and why |
| `carnelian steps FILE.crn [NAME]` | shows [the steps](internals/steps.md) of one function or all the functions in the file |
| `carnelian stubs FILE.crn` | writes the type stub for Python |
| `carnelian cargo ...` | runs Cargo, with errors at the lines of the `.crn` files |
| `carnelian eject` | leaves a project with its Rust, and without Carnelian |
| `carnelian wasm FILE.crn` | builds [WebAssembly](start/limits.md#webassembly) |
| `carnelian serve` | speaks the Language Server Protocol, for an editor |
