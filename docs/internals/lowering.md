# Lowering

`lower` decides what the language means in Rust, and `backend` only writes it down. The forms between
them are a small part of Rust, with the span of the `.crn` file on each line. The backend keeps those
spans for each line it writes (`Rust::origins`), so that an error of rustc can be shown where the
user wrote it.

## Arithmetic

Rust wraps around in a release build when a number does not fit, and the language promises to stop.
So `a + b` becomes `crn::fits(a.checked_add(b), 2)`, in every build. `2` is the line in the `.crn`
file.

`fits` is a helper: a function that the compiler adds to the file that needs it, in a module `crn` at
its end. There is no crate to depend on, and a file that was made stands alone after `eject`. The
module keeps the names of helpers apart from those of the user.

A method call on a bare number needs its type, or Rust does not know which number it is:
`1_i64.checked_add(x)`.

## Names

`type` and `fn` are names like any other in the language and words of Rust; they become `r#type` and
`r#fn`. `self`, `super`, `crate` and `Self` cannot be written that way and get a `_` at the end.

## The last line

A `return` on the last line becomes the value of the block, as people write Rust. Lines after a
`return` are left out, because rustc warns about them.
