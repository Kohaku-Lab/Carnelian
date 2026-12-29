//! SQLite cursor state and row-fetching operations.

use super::{Handle, RawError, RawRow, RawValue};
use std::sync::{Arc, Mutex};

/// Mutable state retained by a cloneable cursor handle.
#[derive(Debug)]
pub(crate) struct CursorState {
    pub(crate) conn: Handle,
    pub(crate) closed: bool,
    pub(crate) columns: Option<Vec<String>>,
    pub(crate) rows: Vec<Vec<RawValue>>,
    pub(crate) pos: usize,
    pub(crate) rowcount: i64,
    pub(crate) lastrowid: Option<i64>,
    pub(crate) arraysize: usize,
}

/// A cloneable cursor handle backed by shared cursor state.
#[derive(Clone, Debug)]
pub struct CursorHandle(pub(crate) Arc<Mutex<CursorState>>);

impl PartialEq for CursorHandle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for CursorHandle {}

impl CursorHandle {
    /// Creates a cursor for a connection.
    pub(crate) fn new(conn: Handle) -> Self {
        Self(Arc::new(Mutex::new(CursorState {
            conn,
            closed: false,
            columns: None,
            rows: Vec::new(),
            pos: 0,
            rowcount: -1,
            lastrowid: None,
            arraysize: 1,
        })))
    }

    /// Fetches the next buffered row.
    pub fn fetchone(&self) -> Result<Option<RawRow>, RawError> {
        self.fetchmany(1).map(|mut rows| rows.pop())
    }

    /// Fetches at most size buffered rows.
    pub fn fetchmany(&self, size: usize) -> Result<Vec<RawRow>, RawError> {
        self.with_state(|s| {
            ensure_open(s)?;
            let columns = s.columns.clone().unwrap_or_default();
            let end = (s.pos + size).min(s.rows.len());
            let rows = s.rows[s.pos..end]
                .iter()
                .map(|values| RawRow { columns: columns.clone(), values: values.clone() })
                .collect();
            s.pos = end;
            Ok(rows)
        })
    }

    /// Fetches all remaining rows.
    pub fn fetchall(&self) -> Result<Vec<RawRow>, RawError> {
        let size = self.with_state(|s| Ok(s.rows.len().saturating_sub(s.pos)))?;
        self.fetchmany(size)
    }

    /// Drains all remaining rows for cursor iteration.
    pub fn drain_remaining(&self) -> Result<Vec<RawRow>, RawError> {
        self.fetchall()
    }

    /// Closes the cursor idempotently.
    pub fn close(&self) {
        self.0.lock().unwrap().closed = true;
    }

    /// Reports whether the cursor is closed.
    pub fn is_closed(&self) -> bool {
        self.0.lock().unwrap().closed
    }

    /// Returns the connection associated with this cursor.
    pub fn connection(&self) -> Handle {
        self.0.lock().unwrap().conn.clone()
    }

    /// Returns result column names.
    pub fn description(&self) -> Option<Vec<String>> {
        self.0.lock().unwrap().columns.clone()
    }

    /// Returns the last statement's row count.
    pub fn rowcount(&self) -> i64 {
        self.0.lock().unwrap().rowcount
    }

    /// Returns the last inserted row id.
    pub fn lastrowid(&self) -> Option<i64> {
        self.0.lock().unwrap().lastrowid
    }

    /// Returns the cursor fetch batch size.
    pub fn arraysize(&self) -> i64 {
        self.0.lock().unwrap().arraysize as i64
    }

    /// Sets the cursor fetch batch size.
    pub fn set_arraysize(&self, size: usize) {
        self.0.lock().unwrap().arraysize = size;
    }

    /// Mutably accesses cursor state.
    pub(crate) fn with_state<T>(
        &self,
        action: impl FnOnce(&mut CursorState) -> Result<T, RawError>,
    ) -> Result<T, RawError> {
        action(&mut self.0.lock().unwrap())
    }
}

/// Rejects operations on closed cursors or connections.
pub(crate) fn ensure_open(state: &CursorState) -> Result<(), RawError> {
    if state.closed {
        Err(RawError::programming("Cannot operate on a closed cursor."))
    } else if state.conn.is_closed() {
        Err(RawError::programming("Cannot operate on a closed database."))
    } else {
        Ok(())
    }
}
