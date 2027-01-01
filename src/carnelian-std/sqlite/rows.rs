//! Reading values and records from one execution of a query.

use std::collections::HashMap;

use rusqlite::Statement;

use super::query::Query;
use super::{Error, Field, Session};

/// A record with named fields or one scalar without column names.
pub trait FromSqlite: Sized {
    /// Names and required flags in declaration order, empty for a scalar.
    const COLUMNS: &'static [(&'static str, bool)] = &[];
    /// Constructs the requested value while this row is current.
    fn from_sqlite(row: &Row<'_>) -> Result<Self, Error>;
}

impl<T: Field> FromSqlite for T {
    fn from_sqlite(row: &Row<'_>) -> Result<Self, Error> {
        row.get(0)
    }
}

/// The fields of a row in declaration order.
pub struct Row<'a> {
    row: &'a rusqlite::Row<'a>,
    columns: &'a [Option<usize>],
    number: usize,
}

impl Row<'_> {
    /// Decodes a value by its SQLite storage class.
    pub fn get<T: Field>(&self, i: usize) -> Result<T, Error> {
        let at = self.columns[i].ok_or_else(|| Error::new("missing column"))?;
        T::read(self.row.get_ref(at)?).map_err(|expected| {
            let name = self.row.as_ref().column_name(at).unwrap_or("?");
            Error::new(format!("row {}, column {name}: expected {expected}", self.number))
        })
    }

    /// A missing column takes the default. A present NULL is still a value.
    pub fn get_or<T: Field>(&self, i: usize, default: impl FnOnce() -> T) -> Result<T, Error> {
        if self.columns[i].is_none() {
            Ok(default())
        } else {
            self.get(i)
        }
    }
}

impl Session {
    /// The first step can refresh the statement's schema, even for an empty result.
    pub fn rows<T: FromSqlite>(&self, query: &Query, extra: bool) -> Result<Vec<T>, Error> {
        let mut stmt = self.prepare(query, true)?;
        let mut rows = stmt.raw_query();
        let Some(first) = rows.next().map_err(|e| self.failure(e))? else {
            drop(rows);
            columns::<T>(&stmt, extra)?;
            return Ok(Vec::new());
        };

        let columns = columns::<T>(first.as_ref(), extra)?;
        let mut items = vec![T::from_sqlite(&Row { row: first, columns: &columns, number: 1 })?];
        while let Some(row) = rows.next().map_err(|e| self.failure(e))? {
            items.push(T::from_sqlite(&Row { row, columns: &columns, number: items.len() + 1 })?);
        }
        Ok(items)
    }
}

/// Resolves exact names once, before converting any row.
fn columns<T: FromSqlite>(stmt: &Statement<'_>, extra: bool) -> Result<Vec<Option<usize>>, Error> {
    if T::COLUMNS.is_empty() {
        if stmt.column_count() != 1 {
            return Err(Error::new("a scalar needs exactly one column"));
        }
        return Ok(vec![Some(0)]);
    }
    let mut names = HashMap::new();
    for (i, name) in stmt.column_names().enumerate() {
        if names.insert(name, i).is_some() {
            return Err(Error::new(format!("duplicate column {name}")));
        }
    }

    let mut columns = Vec::with_capacity(T::COLUMNS.len());
    for &(name, required) in T::COLUMNS {
        let at = names.remove(name);
        if at.is_none() && required {
            return Err(Error::new(format!("missing required column {name}")));
        }
        columns.push(at);
    }
    if !extra && !names.is_empty() {
        return Err(Error::new("unexpected columns in query result"));
    }
    Ok(columns)
}
