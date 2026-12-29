//! SQL parsing and cursor-state helpers for SQLite execution.

use super::connection::ConnectionState;
use super::cursor::CursorState;
use super::{complete_statement, RawError, RawValue};
use rusqlite::{types::Value, Error, Statement};

/// Tests whether the first SQL keyword is data-changing.
pub(crate) fn is_dml(sql: &str) -> bool {
    let text = stripped_sql(sql);
    let end = text.find(|c: char| !c.is_ascii_alphanumeric() && c != '_').unwrap_or(text.len());
    matches!(&text[..end].to_ascii_uppercase()[..], "INSERT" | "UPDATE" | "DELETE" | "REPLACE")
}

/// Removes leading whitespace and SQL comments.
fn stripped_sql(mut sql: &str) -> &str {
    loop {
        sql = sql.trim_start_matches(|c: char| c.is_ascii_whitespace());
        if let Some(rest) = sql.strip_prefix("--") {
            sql = rest.split_once('\n').map_or("", |(_, rest)| rest);
        } else if let Some(rest) = sql.strip_prefix("/*") {
            sql = rest.split_once("*/").map_or("", |(_, rest)| rest);
        } else {
            return sql;
        }
    }
}

/// Reports whether SQL contains only comments, whitespace, and semicolons.
pub(crate) fn is_empty_statement(mut sql: &str) -> bool {
    loop {
        sql = stripped_sql(sql);
        if let Some(rest) = sql.strip_prefix(';') {
            sql = rest;
        } else {
            return sql.is_empty();
        }
    }
}

/// Rejects embedded NUL bytes that SQLite's C API would silently truncate.
pub(crate) fn reject_nul(sql: &str) -> Result<(), RawError> {
    if sql.contains('\0') {
        Err(RawError::programming("the query contains a null character"))
    } else {
        Ok(())
    }
}

/// Rejects multiple SQL statements before preparation so trailing errors are not masked.
pub(crate) fn reject_multiple_statements(sql: &str) -> Result<(), RawError> {
    let bytes = sql.as_bytes();
    let mut at = 0;

    while at < bytes.len() {
        if let Some(next) = skip_non_code(bytes, at) {
            at = next;
            continue;
        }

        if bytes[at] == b';'
            && !is_empty_statement(&sql[..=at])
            && complete_statement(&sql[..=at])
            && !is_empty_statement(&sql[at + 1..])
        {
            return Err(RawError::from(Error::MultipleStatement));
        }
        at += 1;
    }
    Ok(())
}

/// Advances past a quoted literal, quoted identifier, or SQL comment starting at `at`.
fn skip_non_code(bytes: &[u8], at: usize) -> Option<usize> {
    match bytes[at] {
        b'\'' | b'"' | b'`' => Some(skip_delimited(bytes, at + 1, bytes[at])),
        b'[' => Some(skip_bracket(bytes, at + 1)),
        b'-' if bytes.get(at + 1) == Some(&b'-') => Some(skip_line_comment(bytes, at + 2)),
        b'/' if bytes.get(at + 1) == Some(&b'*') => Some(skip_block_comment(bytes, at + 2)),
        _ => None,
    }
}

/// Advances past a single-, double-, or backtick-quoted token with doubled-delimiter escapes.
fn skip_delimited(bytes: &[u8], mut at: usize, quote: u8) -> usize {
    while at < bytes.len() {
        if bytes[at] == quote {
            if bytes.get(at + 1) == Some(&quote) {
                at += 2;
                continue;
            }
            return at + 1;
        }
        at += 1;
    }
    bytes.len()
}

/// Advances past a `[...]` bracket-quoted identifier.
fn skip_bracket(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() {
        if bytes[at] == b']' {
            return at + 1;
        }
        at += 1;
    }
    bytes.len()
}

/// Advances past a `-- ...` line comment.
fn skip_line_comment(bytes: &[u8], mut at: usize) -> usize {
    while at < bytes.len() {
        if bytes[at] == b'\n' {
            return at + 1;
        }
        at += 1;
    }
    bytes.len()
}

/// Advances past a `/* ... */` block comment.
fn skip_block_comment(bytes: &[u8], mut at: usize) -> usize {
    while at + 1 < bytes.len() {
        if bytes[at] == b'*' && bytes[at + 1] == b'/' {
            return at + 2;
        }
        at += 1;
    }
    bytes.len()
}

/// Rejects named placeholders when bindings were supplied positionally.
pub(crate) fn reject_named_placeholders(stmt: &Statement<'_>) -> Result<(), RawError> {
    for index in 1..=stmt.parameter_count() {
        if let Some(name) = stmt.parameter_name(index) {
            if name.starts_with([':', '@', '$']) {
                return Err(RawError::programming(format!(
                    "Binding {index} ('{name}') is a named parameter, but you supplied a \
                     sequence which requires nameless (qmark) placeholders."
                )));
            }
        }
    }
    Ok(())
}

/// Clears rows while retaining statement metadata.
pub(crate) fn clear_rows(state: &mut CursorState) {
    state.columns = None;
    state.rows.clear();
    state.pos = 0;
}

/// Clears result rows and resets rowcount while preserving `lastrowid`.
pub(crate) fn clear_result(state: &mut CursorState) {
    clear_rows(state);
    state.rowcount = -1;
}

/// Binds named parameters by exact or bare parameter name.
pub(crate) fn bind_named(
    stmt: &Statement<'_>,
    params: &[(String, RawValue)],
) -> Result<Vec<Value>, RawError> {
    (1..=stmt.parameter_count())
        .map(|index| {
            let name = stmt.parameter_name(index).ok_or_else(|| {
                RawError::programming(format!(
                    "Binding {index} has no name, but you supplied a dictionary \
                     (which has only names)."
                ))
            })?;

            params
                .iter()
                .find(|(key, _)| key == name || key == &name[1..])
                .map(|(_, value)| value.to_value())
                .ok_or_else(|| {
                    RawError::programming(format!(
                        "You did not supply a value for binding parameter {name}."
                    ))
                })
        })
        .collect()
}

/// Validates the number of values supplied to a statement.
pub(crate) fn validate_count(got: usize, expected: usize) -> Result<(), RawError> {
    if got == expected {
        Ok(())
    } else {
        Err(RawError::from(Error::InvalidParameterCount(got, expected)))
    }
}

/// Starts Python-style implicit transactions for DML statements.
pub(crate) fn begin_if_needed(state: &ConnectionState, sql: &str) -> Result<(), RawError> {
    if !is_dml(sql) || state.isolation.is_none() || !state.conn.is_autocommit() {
        return Ok(());
    }
    let begin = match state.isolation.as_deref() {
        Some("") => "BEGIN",
        Some(level) => {
            return state.conn.execute_batch(&format!("BEGIN {level}")).map_err(RawError::from)
        }
        None => return Ok(()),
    };

    state.conn.execute_batch(begin).map_err(RawError::from)
}
