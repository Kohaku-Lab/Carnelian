//! Values, rows, and errors used by the SQLite runtime.

use rusqlite::{ffi, types::Value, Error};

/// A SQLite value independent of rusqlite's lifetime parameters.
#[derive(Clone, Debug, PartialEq)]
pub enum RawValue {
    Null,
    Int(i64),
    Float(f64),
    Text(String),
    Blob(Vec<u8>),
}

/// The Python-compatible category of a SQLite error.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ErrorKind {
    Operational,
    Integrity,
    Programming,
    Interface,
    Data,
    Internal,
    NotSupported,
    Database,
    Warning,
}

/// A portable SQLite error with primary and extended result codes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawError {
    pub kind: ErrorKind,
    pub code: i64,
    pub extended_code: i64,
    pub message: String,
}

/// A fetched row with its column names and values.
#[derive(Clone, Debug, PartialEq)]
pub struct RawRow {
    pub columns: Vec<String>,
    pub values: Vec<RawValue>,
}

impl RawValue {
    /// Converts a public value into rusqlite's owned value type.
    pub(crate) fn to_value(&self) -> Value {
        match self {
            Self::Null => Value::Null,
            Self::Int(v) => Value::Integer(*v),
            Self::Float(v) => Value::Real(*v),
            Self::Text(v) => Value::Text(v.clone()),
            Self::Blob(v) => Value::Blob(v.clone()),
        }
    }

    /// Converts a rusqlite value into a public value.
    pub(crate) fn from_value(v: Value) -> Self {
        match v {
            Value::Null => Self::Null,
            Value::Integer(v) => Self::Int(v),
            Value::Real(v) => Self::Float(v),
            Value::Text(v) => Self::Text(v),
            Value::Blob(v) => Self::Blob(v),
        }
    }
}

impl RawError {
    /// Creates a wrapper error with no SQLite result code.
    pub(crate) fn programming(message: impl Into<String>) -> Self {
        Self { kind: ErrorKind::Programming, code: 0, extended_code: 0, message: message.into() }
    }

    /// Creates a wrapper error with a given category and no SQLite result code.
    fn plain(kind: ErrorKind, message: impl Into<String>) -> Self {
        Self { kind, code: 0, extended_code: 0, message: message.into() }
    }
}

impl From<Error> for RawError {
    fn from(error: Error) -> Self {
        match error {
            Error::SqliteFailure(e, message) => sqlite_error(e, message),
            Error::SqlInputError { error: e, msg, .. } => sqlite_error(e, Some(msg)),
            Error::MultipleStatement => {
                Self::programming("You can only execute one statement at a time.")
            }

            Error::InvalidParameterCount(got, expected) => Self::programming(format!(
                "Incorrect number of bindings supplied. The current statement uses \
                 {expected}, and there are {got} supplied."
            )),
            Error::InvalidParameterName(name) => Self::programming(format!(
                "You did not supply a value for binding parameter {name}."
            )),
            Error::Empty => Self::programming("query is empty"),

            Error::Utf8Error(_, error) => Self::plain(ErrorKind::Operational, error.to_string()),
            Error::FromSqlConversionFailure(_, _, error) => {
                Self::plain(ErrorKind::Operational, error.to_string())
            }
            other => Self::plain(ErrorKind::Interface, other.to_string()),
        }
    }
}

/// Maps a low-level SQLite error and its clean message into a portable error.
fn sqlite_error(error: ffi::Error, message: Option<String>) -> RawError {
    let extended = i64::from(error.extended_code.get());
    let code = extended & 0xff;
    let kind = match code {
        19 | 20 => ErrorKind::Integrity,
        21 | 25 => ErrorKind::Interface,
        2 | 12 => ErrorKind::Internal,
        18 => ErrorKind::Data,
        1 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 13 | 14 | 15 | 16 | 17 => ErrorKind::Operational,
        _ => ErrorKind::Database,
    };

    RawError {
        kind,
        code,
        extended_code: extended,
        message: message.unwrap_or_else(|| error.to_string()),
    }
}
