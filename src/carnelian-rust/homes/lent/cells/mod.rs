//! The cells of a borrowed list or dictionary that stay with their owner.

mod fitting;
mod origins;
mod passing;

pub use passing::cells;
