//! Carnelian: a statically typed language that reads like Python and compiles to Rust.
//!
//! The modules, from the bottom to the top. Each may use only those before it
//! (`tests/compiler/layers.rs`):
//! - source: files and positions in them
//! - diagnostics: what is wrong, where, and how to repair it
//! - syntax: text to tree, and tree to text
//! - types: types, signatures and the built-in functions
//! - imports: the public API of Rust crates, as signatures
//! - program: a program whose names and types are settled
//! - check: tree to program, with every rule of the language
//! - lower: program to the few forms the backends know
//! - backend: Rust source, and its Python binding
//! - cargo: runs cargo and maturin, and brings their errors back to the `.crn` file
//! - cli: the `carnelian` command

pub mod backend;
pub mod cargo;
pub mod check;
pub mod cli;
pub mod diagnostics;
pub mod imports;
pub mod lower;
pub mod program;
pub mod source;
pub mod syntax;
pub mod types;

/// Version of the crate and of the wheel.
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
