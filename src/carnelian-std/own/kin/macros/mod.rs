//! What a program writes for its classes with others below them. Rust lets only the crate of a class do this.
//!
//! - `handles`: the handle that may lead to any kind of a class, once for each file
//! - `family`: what every kind of a class does, and its handle
//! - `kind`: of which classes an object of another one is a kind

mod family;
mod handles;
mod kind;
