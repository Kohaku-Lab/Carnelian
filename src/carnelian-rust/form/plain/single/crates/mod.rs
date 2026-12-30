//! Calls across the crate boundary. A Rust result is converted on its successful path only.
//!
//! - `calls`: the receiver, callee, type arguments and file operations
//! - `inputs`: what each Rust parameter receives
//! - `results`: what the call or the next iteration gives
//! - `conversions`: the expressions in the conversion table

mod calls;
mod conversions;
mod inputs;
mod results;
