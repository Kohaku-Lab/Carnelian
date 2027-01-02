# Editors

## The server

`carnelian serve` (`src/carnelian-rust/serve/`) speaks the Language Server Protocol over standard input and output. It is a
part of the compiler, so whoever has the command has the server of the same version. It needs no crate: messages are JSON,
which `imports/json.rs` reads and writes.

One thread reads messages and another one takes them. The files are checked when nothing came for 150 ms, so typing does not
wait for a check of each letter. Then every open file is checked, because a change in one can be a mistake in
another. A check sees the text of each open file and the disk for the rest (`opened` in `cargo/near.rs`).

A file is checked as `carnelian check` does it. The repairs stand under the message, a line for each. Those
with an edit are quick fixes, as long as the file can still be read with them, and one that keeps the meaning is the preferred
one. Lines count from 0 and
columns in units of UTF-16, as the protocol has it (`serve/places.rs`). If the compiler panics, the file keeps the mistakes it
had, and the server goes on.

For an unhandled error the preferred edit can change both the call and the enclosing function header. Apply all edits
of one action to the same source version, then check the whole file again: the caller may now need its own `or raise`
or already have a handler. A missing parameter type has a placeholder such as `box: ...`, not a quick fix. A query for
all repairs must include the last line through its last UTF-16 code unit.

A file is laid out as `carnelian format` does it, from what is in the editor. One with a mistake stays as it is.

`tests/python/test_serve.py` talks to the real command.

## VS Code

`editors/vscode/` holds a grammar for the colors and a client that starts the server. The grammar works with
patterns and knows no types: a name with a capital is a type, and one before `(` is a function. `or raise`, `or stop` and `fallback`
have the color of `try`, and not that of the `or` between two conditions. The body of `rust:` has the colors of Rust.

`npm test` reads programs with the library that VS Code uses. It takes the keywords from `syntax/token.rs`, so a new one
without a color fails, and goes through every example, so a text that does not end fails too.
