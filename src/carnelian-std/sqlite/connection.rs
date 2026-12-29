//! SQLite connection handles and module-level helper functions.

use super::{CursorHandle, RawError};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::{Connection, OpenFlags, TransactionState};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// Shared connection state that closes through RAII when the final handle drops.
pub(crate) struct ConnectionInner {
    pub(crate) state: Mutex<Option<ConnectionState>>,
    pub(crate) interrupt: Mutex<Option<rusqlite::InterruptHandle>>,
}

/// A live rusqlite connection and its configured isolation level.
pub(crate) struct ConnectionState {
    pub(crate) conn: Connection,
    pub(crate) isolation: Option<String>,
}

/// A cloneable handle to one SQLite connection.
#[derive(Clone)]
pub struct Handle(pub(crate) Arc<ConnectionInner>);

impl PartialEq for Handle {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}
impl Eq for Handle {}

/// Opens a SQLite database with Python-compatible connection settings.
pub fn connect(
    database: &str,
    timeout: f64,
    isolation_level: Option<&str>,
    uri: bool,
) -> Result<Handle, RawError> {
    Handle::connect(database, timeout, isolation_level, uri)
}

impl Handle {
    /// Opens a SQLite connection and configures its timeout and isolation mode.
    pub fn connect(
        database: &str,
        timeout: f64,
        isolation_level: Option<&str>,
        uri: bool,
    ) -> Result<Self, RawError> {
        let isolation = normalize_isolation(isolation_level)?;
        let mut flags = OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_CREATE
            | OpenFlags::SQLITE_OPEN_NO_MUTEX;
        if uri {
            flags |= OpenFlags::SQLITE_OPEN_URI;
        }

        // Bundled SQLite enables SQLITE_USE_URI; prefix `file:` paths when `uri` is false.
        let target = if !uri && database.starts_with("file:") {
            format!("./{database}")
        } else {
            database.to_owned()
        };
        let conn = Connection::open_with_flags(&target, flags).map_err(RawError::from)?;
        conn.execute_batch("PRAGMA foreign_keys = OFF").map_err(RawError::from)?;
        conn.busy_timeout(duration(timeout)).map_err(RawError::from)?;
        let interrupt = conn.get_interrupt_handle();

        Ok(Self(Arc::new(ConnectionInner {
            state: Mutex::new(Some(ConnectionState { conn, isolation })),
            interrupt: Mutex::new(Some(interrupt)),
        })))
    }

    /// Creates a cursor associated with this connection.
    pub fn cursor(&self) -> Result<CursorHandle, RawError> {
        if self.is_closed() {
            Err(RawError::programming("Cannot operate on a closed database."))
        } else {
            Ok(CursorHandle::new(self.clone()))
        }
    }

    /// Commits the active transaction, if any.
    pub fn commit(&self) -> Result<(), RawError> {
        self.with_conn(|c| {
            if c.is_autocommit() {
                Ok(())
            } else {
                c.execute_batch("COMMIT").map_err(RawError::from)
            }
        })
    }

    /// Rolls back the active transaction, if any.
    pub fn rollback(&self) -> Result<(), RawError> {
        self.with_conn(|c| {
            if c.is_autocommit() {
                Ok(())
            } else {
                c.execute_batch("ROLLBACK").map_err(RawError::from)
            }
        })
    }

    /// Closes the connection idempotently.
    pub fn close(&self) {
        *self.0.interrupt.lock().unwrap() = None;
        *self.0.state.lock().unwrap() = None;
    }

    /// Reports whether the connection has been closed.
    pub fn is_closed(&self) -> bool {
        self.0.state.lock().unwrap().is_none()
    }

    /// Reports whether SQLite currently has an active transaction.
    pub fn in_transaction(&self) -> Result<bool, RawError> {
        self.with_conn(|c| Ok(!c.is_autocommit()))
    }

    /// Returns the total number of changes made through this connection.
    pub fn total_changes(&self) -> Result<i64, RawError> {
        self.with_conn(|c| Ok(c.total_changes() as i64))
    }

    /// Returns the number of changes made by the last statement.
    pub fn changes(&self) -> Result<i64, RawError> {
        self.with_conn(|c| Ok(c.changes() as i64))
    }

    /// Returns the configured isolation level.
    pub fn isolation_level(&self) -> Result<Option<String>, RawError> {
        self.with_state(|state| Ok(state.isolation.clone()))
    }

    /// Changes the isolation level and commits before enabling autocommit.
    pub fn set_isolation_level(&self, level: Option<&str>) -> Result<(), RawError> {
        let normalized = normalize_isolation(level)?;
        let mut guard = self.0.state.lock().unwrap();
        let state = guard
            .as_mut()
            .ok_or_else(|| RawError::programming("Cannot operate on a closed database."))?;

        if normalized.is_none() && !state.conn.is_autocommit() {
            state.conn.execute_batch("COMMIT").map_err(RawError::from)?;
        }
        state.isolation = normalized;
        Ok(())
    }

    /// Updates the SQLite busy timeout.
    pub fn set_busy_timeout(&self, timeout: f64) -> Result<(), RawError> {
        self.with_conn(|c| c.busy_timeout(duration(timeout)).map_err(RawError::from))
    }

    /// Interrupts a running SQLite operation without taking the connection lock.
    pub fn interrupt(&self) {
        if let Some(handle) = self.0.interrupt.lock().unwrap().as_ref() {
            handle.interrupt();
        }
    }

    /// Copies this database into another connection using canonical lock order.
    pub fn backup(
        &self,
        target: &Handle,
        pages: i64,
        name: &str,
        sleep: f64,
    ) -> Result<(), RawError> {
        if self == target {
            return Err(RawError::programming("cannot backup a database onto itself"));
        }

        let self_address = Arc::as_ptr(&self.0) as usize;
        let target_address = Arc::as_ptr(&target.0) as usize;
        let (src, mut dst) = if self_address < target_address {
            let src = self.0.state.lock().unwrap();
            let dst = target.0.state.lock().unwrap();
            (src, dst)
        } else {
            let dst = target.0.state.lock().unwrap();
            let src = self.0.state.lock().unwrap();
            (src, dst)
        };

        let closed = || RawError::programming("Cannot operate on a closed database.");
        let src = src.as_ref().ok_or_else(closed)?;
        let dst = dst.as_mut().ok_or_else(closed)?;
        if matches!(src.conn.transaction_state(Some(name)), Ok(TransactionState::Write)) {
            return Err(RawError::programming("cannot back up uncommitted changes; commit first"));
        }

        let backup = Backup::new_with_names(&src.conn, name, &mut dst.conn, "main")
            .map_err(RawError::from)?;
        let step = if pages <= 0 { -1 } else { pages.min(i32::MAX as i64) as i32 };
        let pause = duration(sleep);
        loop {
            match backup.step(step).map_err(RawError::from)? {
                StepResult::Done => return Ok(()),
                StepResult::More => {}
                _ => std::thread::sleep(pause),
            }
        }
    }

    /// Runs a closure with the underlying open connection state.
    pub(crate) fn with_state<T>(
        &self,
        action: impl FnOnce(&ConnectionState) -> Result<T, RawError>,
    ) -> Result<T, RawError> {
        let guard = self.0.state.lock().unwrap();
        let state = guard
            .as_ref()
            .ok_or_else(|| RawError::programming("Cannot operate on a closed database."))?;
        action(state)
    }

    /// Runs a closure with the underlying open connection.
    pub(crate) fn with_conn<T>(
        &self,
        action: impl FnOnce(&Connection) -> Result<T, RawError>,
    ) -> Result<T, RawError> {
        self.with_state(|state| action(&state.conn))
    }

    /// Returns all SQL statements needed to recreate this database.
    pub fn iterdump(&self) -> Result<Vec<String>, RawError> {
        crate::sqlite::dump::iterdump(self)
    }
}

/// Converts a seconds value into a safe duration clamped to SQLite's i32 millisecond limit.
fn duration(secs: f64) -> Duration {
    if secs.is_finite() && secs > 0.0 {
        let millis = (secs * 1000.0).min(i32::MAX as f64) as u64;
        Duration::from_millis(millis)
    } else {
        Duration::ZERO
    }
}

/// Normalizes an optional Python isolation level.
fn normalize_isolation(level: Option<&str>) -> Result<Option<String>, RawError> {
    match level {
        None => Ok(None),
        Some("") => Ok(Some(String::new())),
        Some(value) if value.eq_ignore_ascii_case("deferred") => Ok(Some("DEFERRED".into())),
        Some(value) if value.eq_ignore_ascii_case("immediate") => Ok(Some("IMMEDIATE".into())),
        Some(value) if value.eq_ignore_ascii_case("exclusive") => Ok(Some("EXCLUSIVE".into())),
        Some(_) => Err(RawError::programming(
            "isolation_level must be None, '', 'DEFERRED', 'IMMEDIATE', or 'EXCLUSIVE'",
        )),
    }
}

/// Reports whether a SQL string contains one complete statement.
pub fn complete_statement(sql: &str) -> bool {
    let Ok(sql) = std::ffi::CString::new(sql) else { return false };
    unsafe { rusqlite::ffi::sqlite3_complete(sql.as_ptr()) != 0 }
}

/// Returns the SQLite library version string.
pub fn sqlite_version() -> String {
    rusqlite::version().to_owned()
}

/// Returns the SQLite library version as major, minor, and patch numbers.
pub fn sqlite_version_info() -> (i64, i64, i64) {
    let n = rusqlite::version_number() as i64;
    (n / 1_000_000, (n / 1_000) % 1_000, n % 1_000)
}

impl std::fmt::Debug for Handle {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Handle").field("closed", &self.is_closed()).finish()
    }
}
