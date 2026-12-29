//! A language server: what an editor asks while somebody writes, over standard input and output.

mod documents;
mod index;
mod messages;
mod places;
mod server;

pub use server::serve;

#[cfg(test)]
mod tests;
