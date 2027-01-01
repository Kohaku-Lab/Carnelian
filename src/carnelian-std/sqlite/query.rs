//! One prepared statement with a distinct SQLite parameter for each template hole.

use std::rc::Rc;

use rusqlite::{CachedStatement, Error as Failure};

use super::{Session, SqlValue, Value};
use crate::Template;

/// An error without SQL text or data supplied by a caller or a trigger.
#[derive(Clone, Debug)]
pub struct Error {
    pub message: String,
    pub code: Option<i64>,
}

impl Error {
    /// A problem detected outside SQLite.
    pub(super) fn new(message: impl Into<String>) -> Self {
        Self { message: message.into(), code: None }
    }
}

impl From<Failure> for Error {
    /// Keeps SQLite's extended result code, not the possibly data-dependent message.
    fn from(error: Failure) -> Self {
        let raw = match error {
            Failure::SqliteFailure(e, _) | Failure::SqlInputError { error: e, .. } => e,
            Failure::MultipleStatement => return Self::new("expected one SQL statement"),
            Failure::Empty => return Self::new("empty SQL statement"),
            _ => return Self::new("invalid SQL statement or parameter"),
        };
        let code = i64::from(raw.extended_code.get());
        Self { code: Some(code), message: raw.to_string() }
    }
}

/// The typed values of a statement in source order.
pub(super) type Query = Template<Option<Rc<dyn SqlValue>>>;

impl Session {
    /// Prepares one statement and binds fresh values even on cache hits.
    pub(super) fn prepare(&self, query: &Query, rows: bool) -> Result<CachedStatement<'_>, Error> {
        let db = self.connection()?;
        let mut sql = String::new();
        for (i, part) in query.strings().iter().enumerate() {
            if i != 0 {
                sql.push_str(&format!(":crn_{i}"));
            }
            if part.contains('\0') || part.contains(":crn_") {
                return Err(Error::new("NUL and :crn_ are reserved in SQL text"));
            }
            sql.push_str(part);
        }

        let misplaced = || Error::new("use an unquoted template hole for each SQL parameter");
        if sql.contains('?') && has_parameter(&sql) {
            return Err(misplaced());
        }
        self.clear_denial();
        let mut stmt = db.prepare_cached(&sql).map_err(|e| self.failure(e))?;
        if stmt.parameter_count() != query.values().len() {
            return Err(misplaced());
        }
        if (stmt.column_count() != 0) != rows {
            let why = if rows { "expected result columns" } else { "use rows for result columns" };
            return Err(Error::new(why));
        }

        for (at, value) in query.values().iter().enumerate() {
            let i = at + 1;
            if stmt.parameter_name(i) != Some(&format!(":crn_{i}")) {
                return Err(misplaced());
            }
            let value = value.as_deref().map_or(Value::Null, SqlValue::bind);
            if matches!(value, Value::Real(n) if n.is_nan()) {
                return Err(Error::new("NaN cannot be stored in SQLite"));
            }
            stmt.raw_bind_parameter(i, value)?;
        }
        Ok(stmt)
    }

    /// Only changes directly made by this statement count, not those of triggers.
    pub fn execute(&self, query: &Query) -> Result<i64, Error> {
        let mut stmt = self.prepare(query, false)?;
        let db = self.connection()?;
        let before = db.total_changes();
        stmt.raw_execute().map_err(|e| self.failure(e))?;
        Ok(if db.total_changes() == before { 0 } else { db.changes() as i64 })
    }
}

/// A numbered question mark can refer to an existing named slot without adding a parameter.
fn has_parameter(sql: &str) -> bool {
    let mut bytes = sql.bytes().peekable();
    while let Some(b) = bytes.next() {
        match b {
            b'?' => return true,
            b'\'' | b'"' | b'`' | b'[' => {
                let end = if b == b'[' { b']' } else { b };
                bytes.by_ref().find(|&c| c == end);
            }
            b'-' if bytes.next_if_eq(&b'-').is_some() => {
                bytes.by_ref().find(|&c| c == b'\n');
            }

            b'/' if bytes.next_if_eq(&b'*').is_some() => {
                while let Some(c) = bytes.next() {
                    if c == b'*' && bytes.next_if_eq(&b'/').is_some() {
                        break;
                    }
                }
            }
            _ => (),
        }
    }
    false
}
