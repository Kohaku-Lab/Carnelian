//! SQLite statement execution, parameter binding, and transactions.

use super::connection::ConnectionState;
use super::cursor::{ensure_open, CursorHandle, CursorState};
use super::helpers::{
    begin_if_needed, bind_named, clear_result, clear_rows, is_dml, is_empty_statement,
    reject_multiple_statements, reject_named_placeholders, reject_nul, validate_count,
};
use super::{RawError, RawValue};
use rusqlite::{params_from_iter, types::Value, ToSql};

/// Buffered result and metadata returned by one statement.
type StatementResult = (Option<Vec<String>>, Vec<Vec<RawValue>>, i64, i64);

impl CursorHandle {
    /// Executes one positional SQL statement.
    pub fn execute(&self, sql: &str, params: &[RawValue]) -> Result<(), RawError> {
        let values = params.iter().map(RawValue::to_value).collect();
        self.execute_values(sql, values, true)
    }

    /// Executes one SQL statement with named bindings.
    pub fn execute_named(&self, sql: &str, params: &[(String, RawValue)]) -> Result<(), RawError> {
        self.with_state(|s| ensure_open(s))?;
        if let Err(error) = validate_single_sql(sql) {
            self.reset_on_error();
            return Err(error);
        }
        if is_empty_statement(sql) {
            return self.execute_values(sql, Vec::new(), false);
        }

        let conn = self.connection();
        let bound = conn.with_state(|state| {
            let stmt = state.conn.prepare(sql).map_err(RawError::from)?;
            bind_named(&stmt, params)
        });
        let values = match bound {
            Ok(values) => values,
            Err(error) => {
                self.reset_on_error();
                return Err(error);
            }
        };

        self.execute_values(sql, values, false)
    }

    /// Executes one DML statement for every positional batch.
    pub fn executemany(&self, sql: &str, batches: &[Vec<RawValue>]) -> Result<(), RawError> {
        let values =
            batches.iter().map(|batch| batch.iter().map(RawValue::to_value).collect()).collect();
        self.executemany_values(sql, values, true)
    }

    /// Executes one DML statement for every named batch.
    pub fn executemany_named(
        &self,
        sql: &str,
        batches: &[Vec<(String, RawValue)>],
    ) -> Result<(), RawError> {
        self.with_state(|s| ensure_open(s))?;
        if let Err(error) = validate_single_sql(sql) {
            self.reset_on_error();
            return Err(error);
        }

        let conn = self.connection();
        let bound = conn.with_state(|state| {
            let stmt = state.conn.prepare(sql).map_err(RawError::from)?;
            batches.iter().map(|batch| bind_named(&stmt, batch)).collect()
        });
        let values = match bound {
            Ok(values) => values,
            Err(error) => {
                self.reset_on_error();
                return Err(error);
            }
        };

        self.executemany_values(sql, values, false)
    }

    /// Executes a script after committing any active transaction.
    pub fn executescript(&self, script: &str) -> Result<(), RawError> {
        self.with_state(|s| {
            ensure_open(s)?;
            reject_nul(script)?;
            s.conn.with_state(|state| {
                if !state.conn.is_autocommit() {
                    state.conn.execute_batch("COMMIT").map_err(RawError::from)?;
                }
                state.conn.execute_batch(script).map_err(RawError::from)
            })?;

            s.rowcount = -1;
            Ok(())
        })
    }

    /// Executes one statement and updates cursor metadata.
    fn execute_values(
        &self,
        sql: &str,
        values: Vec<Value>,
        positional: bool,
    ) -> Result<(), RawError> {
        self.with_state(|s| {
            ensure_open(s)?;
            if let Err(error) = validate_single_sql(sql) {
                clear_result(s);
                return Err(error);
            }
            if is_empty_statement(sql) {
                return empty_statement(s, values);
            }

            let res = s.conn.with_state(|state| run_statement(state, sql, &values, positional));
            let result = match res {
                Ok(result) => result,
                Err(error) => {
                    clear_result(s);
                    return Err(error);
                }
            };

            s.columns = result.0;
            s.rows = result.1;
            s.pos = 0;
            s.rowcount = result.2;
            s.lastrowid = Some(result.3);
            Ok(())
        })
    }

    /// Executes one prepared DML statement repeatedly.
    fn executemany_values(
        &self,
        sql: &str,
        batches: Vec<Vec<Value>>,
        positional: bool,
    ) -> Result<(), RawError> {
        self.with_state(|s| {
            ensure_open(s)?;
            if let Err(error) = validate_single_sql(sql) {
                clear_result(s);
                return Err(error);
            }

            let conn = s.conn.clone();
            let res = conn.with_state(|state| run_executemany(state, sql, &batches, positional));
            let rowcount = match res {
                Ok(rowcount) => rowcount,
                Err(error) => {
                    clear_result(s);
                    return Err(error);
                }
            };

            clear_rows(s);
            s.rowcount = rowcount;
            Ok(())
        })
    }

    /// Clears buffered results and resets `rowcount` after a failed statement.
    fn reset_on_error(&self) {
        let _ = self.with_state(|s| {
            clear_result(s);
            Ok(())
        });
    }
}

/// Validates that SQL contains no NUL bytes and at most one statement.
fn validate_single_sql(sql: &str) -> Result<(), RawError> {
    reject_nul(sql)?;
    reject_multiple_statements(sql)
}

/// Handles whitespace, comment-only, and bare-semicolon SQL.
fn empty_statement(state: &mut CursorState, values: Vec<Value>) -> Result<(), RawError> {
    clear_result(state);
    validate_count(values.len(), 0)?;
    state.lastrowid = Some(state.conn.with_conn(|conn| Ok(conn.last_insert_rowid()))?);
    Ok(())
}

/// Runs a prepared statement and returns its buffered result.
fn run_statement(
    state: &ConnectionState,
    sql: &str,
    values: &[Value],
    positional: bool,
) -> Result<StatementResult, RawError> {
    let mut stmt = state.conn.prepare(sql).map_err(RawError::from)?;
    if positional && !values.is_empty() {
        reject_named_placeholders(&stmt)?;
    }
    validate_count(values.len(), stmt.parameter_count())?;
    begin_if_needed(state, sql)?;

    let names = stmt.column_names().map(ToOwned::to_owned).collect::<Vec<_>>();
    let count = stmt.column_count();
    let params: Vec<&dyn ToSql> = values.iter().map(|v| v as &dyn ToSql).collect();

    let rows = if count > 0 {
        query_rows(&mut stmt, params)?
    } else {
        stmt.execute(params_from_iter(params)).map_err(RawError::from)?;
        Vec::new()
    };

    let rowcount = if is_dml(sql) { state.conn.changes() as i64 } else { -1 };
    Ok((if count > 0 { Some(names) } else { None }, rows, rowcount, state.conn.last_insert_rowid()))
}

/// Runs all parameter batches for `executemany` and returns the combined rowcount.
fn run_executemany(
    state: &ConnectionState,
    sql: &str,
    batches: &[Vec<Value>],
    positional: bool,
) -> Result<i64, RawError> {
    let mut stmt = state.conn.prepare(sql).map_err(RawError::from)?;
    if stmt.readonly() {
        return Err(RawError::programming("executemany() can only execute DML statements."));
    }
    if positional && batches.iter().any(|batch| !batch.is_empty()) {
        reject_named_placeholders(&stmt)?;
    }
    for values in batches {
        validate_count(values.len(), stmt.parameter_count())?;
    }

    if !batches.is_empty() {
        begin_if_needed(state, sql)?;
    }

    let mut changed = 0_i64;
    for values in batches {
        let params: Vec<&dyn ToSql> = values.iter().map(|v| v as &dyn ToSql).collect();
        if stmt.column_count() > 0 {
            let mut rows = stmt.query(params_from_iter(params)).map_err(RawError::from)?;
            while rows.next().map_err(RawError::from)?.is_some() {}
        } else {
            stmt.execute(params_from_iter(params)).map_err(RawError::from)?;
        }
        changed += state.conn.changes() as i64;
    }

    Ok(if is_dml(sql) { changed } else { -1 })
}

/// Reads all rows from a query statement.
fn query_rows(
    stmt: &mut rusqlite::Statement<'_>,
    params: Vec<&dyn ToSql>,
) -> Result<Vec<Vec<RawValue>>, RawError> {
    let mut query = stmt.query(params_from_iter(params)).map_err(RawError::from)?;
    let mut data = Vec::new();

    while let Some(row) = query.next().map_err(RawError::from)? {
        let mut values = Vec::new();
        for index in 0..row.as_ref().column_count() {
            values.push(RawValue::from_value(row.get(index).map_err(RawError::from)?));
        }
        data.push(values);
    }
    Ok(data)
}
