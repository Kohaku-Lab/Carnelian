//! SQLite connections, bound parameters and typed rows.

mod connection;
mod query;
mod rows;
mod values;

pub use connection::open;
use connection::Session;

/// The shared connection kept by a Database.
pub type Handle = std::rc::Rc<Session>;
/// The shared decision kept by a Transaction.
pub type Guard = std::rc::Rc<connection::Block>;
pub use query::Error;
pub use rows::{FromSqlite, Row};
pub use rusqlite::types::{Value, ValueRef};
pub use values::{Field, SqlValue};
