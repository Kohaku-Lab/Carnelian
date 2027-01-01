//! Types and optional services for programs of Carnelian.
//!
//! [`Dict`] and [`Set`] keep the order in which things came, as those of Python do, and take something out in
//! the same short time wherever it stands.

mod apart;
mod csv;
mod dict;
mod errors;
pub mod iteration;

mod once;
mod records;
#[cfg(feature = "serde")]
mod serialization;
mod set;
mod template;

#[cfg(feature = "bigint")]
pub mod bigint;
#[cfg(feature = "diff")]
pub use similar as diff;
#[cfg(feature = "hashlib")]
pub mod hashlib;
#[cfg(feature = "http")]
pub mod http;
#[cfg(feature = "log")]
pub mod log;
#[cfg(feature = "own")]
pub mod own;
#[cfg(feature = "random")]
pub mod random;
#[cfg(feature = "serde")]
pub use serde;
pub mod shared;
#[cfg(feature = "signal")]
pub mod signal;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(feature = "sqlite")]
pub use sqlite::FromSqlite;
#[cfg(feature = "term")]
pub mod term;

pub use apart::{Apart, ApartRc, Copies, Pointer};
pub use csv::{CsvError, CsvReader, CsvRow, CsvWriter, FromCell, FromCsv, ToCell, ToCsv};
pub use dict::{
    Changed, Dict, IntoIter, IntoKeys, IntoValues, Iter, IterMut, Keys, Values, ValuesMut, Walk,
};
pub use errors::{Exception, IndexError, Parsed, RuntimeError, TypeError, ValueError};
pub use hashbrown::Equivalent;
pub use iteration::{Iter as Iterating, PlainIter};
pub use once::Once;
pub use records::{FieldError, FromJson, JsonReader, JsonToken, JsonWriter, ToJson};
pub use set::{IntoMembers, Members, Set};
pub use shared::plain::{List, Shared};
pub use template::Template;
