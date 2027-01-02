# In a Cargo project

`carnelian new shop` creates a runnable project. `carnelian new shop --lib` creates a Rust library.
For a Python package, see [For Python](../python/wheels.md).

To add a module to an existing project, put `rank.crn` beside `lib.rs` in `src/` and add these dependencies:

```toml
[dependencies]
carnelian-std = { git = "https://github.com/Kohaku-Lab/Carnelian" }

[build-dependencies]
carnelian = { git = "https://github.com/Kohaku-Lab/Carnelian" }
```

```rust
// build.rs
fn main() {
    carnelian::build("src");
}
```

```rust
// src/lib.rs
include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));
```

Rust can now call `crate::rank` just as if the source were `rank.rs`. For a subdirectory like `src/text/`, use
`include!(concat!(env!("OUT_DIR"), "/text/carnelian.rs"));` in its `mod.rs`.
Where one file uses two folders, include both of them: they may share types, which stand in one of them.

Call `carnelian_tracebacks::install();` at the start of `main` so stops in `.crn` code print Carnelian tracebacks while pure Rust panics keep Rust's own hook.

`carnelian-std` supplies ordered dicts and sets. Its optional features provide services such as `random`.
Programs that keep one value inside of another with [`own`](types.md#shared-lent-or-handed-over), such as a
`list[own Player]` or a field `own Player`, need `features = ["own"]`. A parameter or a result such as `own list[str]`
does not. The build says so if the feature is missing.
For `bigint`, add `features = ["bigint"]` to that dependency. `carnelian_std::bigint::BigInt` holds small signed
integers inline. Use `.into()` in either direction for an owned `num_bigint::BigInt`. For a function taking
`&num_bigint::BigInt`, pass `&n.to_num()`; this borrows a large number and converts a small one to a temporary.
Slices of the two types have different layouts: convert the elements into a new vector before borrowing its slice.
Add `features = ["random"]` to that dependency when using `std.random`. The
[standard library](../library/README.md) lists the features by module. `carnelian run` and Python imports
select them automatically.

Run `cargo test` to include the `test_` functions. `carnelian cargo check` maps errors in generated Rust back to the
`.crn` lines. Other Cargo commands work after `carnelian cargo` too.

## Your own Rust in a program

Run `carnelian new shop` and `cd shop`. Keep `main()` in `src/shop.crn` and put a Rust function in
`src/catalog.rs`:

```rust
pub fn normalize(name: &str) -> String {
    name.split_whitespace().collect::<String>().to_lowercase()
}
```

In `src/main.rs`, add this line above `include!`:

```rust
pub mod catalog;
```

Use different names for a declared Rust module and a `.crn` file in the same folder. To put
`src/model/x.crn` beside Rust code, declare `pub mod model;` in `src/main.rs` and put
`include!(concat!(env!("OUT_DIR"), "/model/carnelian.rs"));` in `src/model/mod.rs`.
With `src/x.crn` and `src/x/y.crn`, Rust sees `x::y` and Carnelian uses `from .x.y import value`.

Replace `src/shop.crn` with:

```python
from rust.crate.catalog import normalize


def main():
    print(normalize("Green Tea"))
```

`cargo run` prints `greentea`. `rust.crate` names the Rust of this project, so run the project rather
than the `.crn` file alone. To check the whole project, use `carnelian cargo check`.

## Types from the Rust beside it

Run `carnelian new freight --lib` and `cd freight`. Define a ticket in `src/model.rs`:

```rust
#[derive(Clone, Debug, PartialEq)]
pub struct Ticket {
    pub number: i64,
}
```

Add this line to `src/lib.rs` above `include!`:

```rust
pub mod model;
```

Replace `src/freight.crn` with the function that reads it. `rust.crate` means this crate:

```python
from rust.crate.model import Ticket


def summary(ticket: view Ticket) -> str:
    return f"Shipment {ticket.number}"
```

Call the function from `src/main.rs`:

```rust
use freight::model::Ticket;

fn main() {
    let ticket = Ticket { number: 42 };
    println!("{}", freight::summary(&ticket));
}
```

`cargo run` prints `Shipment 42`.

A Rust struct or enum with accessible fields of known types and `Clone`, `Debug` and `PartialEq` works like a
Carnelian type: construct it from fields, update fields and match variants. `pub(crate)` is visible within the
project. Use other types through their functions and methods.

`view Ticket` takes a `&Ticket` and `own Ticket` a `Ticket`, so Rust can pass what it has. Without `view` or
`own`, a Rust struct is shared like a class: a result `-> Ticket` is an `Rc<RefCell<Ticket>>`.

Rust can use types from `.crn` files in the same build. Put a trait that Rust implements in a `.crn` file without
`rust.crate` imports. Build modules using `rust.crate` with Cargo rather than `carnelian run`.

## Leave Carnelian

`carnelian eject` writes a formatted `.rs` file beside each `.crn` file and replaces `include!` with module
declarations. It removes the compiler from `Cargo.toml` and its call from `build.rs`, deleting the build script
if it has no other work. The `.crn` files stay but no longer participate in the build. Dependencies used by the
generated Rust, including `carnelian-std`, stay in place. Check failures leave the project unchanged.

## Rust in a program

A `rust:` block supplies a whole function body. Its Carnelian signature describes the inputs, result and errors.

```python
def energy(data: view list[float]) -> float:
    """The sum of all squares."""
    rust:
        data.iter().map(|x| x * x).sum()
```

Here `data` is `&[f64]`. With `mutable data: view list[float]` it would be `&mut Vec<f64>`, and without `view`
`&Rc<RefCell<Vec<f64>>>`. The result has the type of the [table](types.md) too: write
`-> own list[float]` to return a `Vec<f64>`. The compiler treats the result as new and each `mutable` input as
changed.

---

[For Rust: all pages](README.md)
