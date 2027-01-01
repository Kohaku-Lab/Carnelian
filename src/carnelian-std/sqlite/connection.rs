//! A connection and the single transaction shared by all its handles.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OpenFlags};

use super::Error;

/// The connection and the transaction status expected by the application.
#[derive(Debug)]
pub struct Session {
    db: Connection,
    control: Arc<AtomicBool>,
    denied: Arc<Mutex<Option<String>>>,
    managed: Cell<bool>,
    unusable: Cell<bool>,
}

/// One transaction decision shared by all names of a block.
#[derive(Debug)]
pub struct Block {
    session: Rc<Session>,
    done: Cell<bool>,
    entered: Cell<bool>,
}

impl crate::ApartRc for Session {
    fn apart_rc(this: &Rc<Self>, _: &mut crate::Copies) -> Rc<Self> {
        this.clone()
    }
}

impl crate::ApartRc for Block {
    fn apart_rc(this: &Rc<Self>, _: &mut crate::Copies) -> Rc<Self> {
        this.clone()
    }
}

/// Opens a literal filename with foreign keys enabled and a bounded wait for locks.
pub fn open(path: &str, timeout: f64) -> Result<Rc<Session>, Error> {
    let millis = timeout * 1000.0;
    if !(0.0..=f64::from(i32::MAX)).contains(&millis) || path.contains('\0') {
        return Err(Error::new("invalid database path or timeout"));
    }
    let flags = OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_CREATE;
    let mut db = Connection::open_with_flags(path, flags)?;
    db.busy_timeout(Duration::from_millis(millis as u64))?;
    db.execute_batch("PRAGMA foreign_keys = ON")?;

    let control = Arc::new(AtomicBool::new(false));
    let allowed = control.clone();
    let denied = Arc::new(Mutex::new(None));
    let reason = denied.clone();
    db.authorizer(Some(move |ctx: AuthContext<'_>| {
        use Authorization::{Allow, Deny};

        let message = match ctx.action {
            AuthAction::Transaction { .. } if allowed.load(Ordering::Relaxed) => return Allow,
            AuthAction::Transaction { .. } | AuthAction::Savepoint { .. } => {
                "manual transaction control is not allowed; use `with (db.transaction() or raise):` \
                 to commit on success or roll back on error"
                    .to_owned()
            }

            AuthAction::Pragma { pragma_name, pragma_value: Some(value) } => {
                let Some(why) = protected(pragma_name, value) else { return Allow };
                format!("PRAGMA {pragma_name} is protected: {why}")
            }
            _ => return Allow,
        };

        *reason.lock().unwrap() = Some(message);
        Deny
    }))?;

    let (managed, unusable) = (Cell::new(false), Cell::new(false));
    Ok(Rc::new(Session { db, control, denied, managed, unusable }))
}

/// Settings that would invalidate constraints, rollback or statement results.
fn protected(name: &str, value: &str) -> Option<&'static str> {
    let reason = match name.to_ascii_lowercase().as_str() {
        "foreign_keys" => {
            if ["1", "on", "yes", "true"].iter().any(|v| value.eq_ignore_ascii_case(v)) {
                return None;
            }
            "foreign keys are always enforced; leave foreign_keys ON"
        }
        "busy_timeout" => "set the wait in seconds with `connect(path, timeout=...)` instead",
        "count_changes" => "execute returns the change count; remove this PRAGMA",
        "ignore_check_constraints" => "CHECK constraints must hold; remove this PRAGMA",

        "journal_mode" | "synchronous" => "keep transaction recovery enabled; remove this PRAGMA",
        "writable_schema" | "schema_version" => "use CREATE or ALTER to change the schema instead",
        _ => return None,
    };
    Some(reason)
}

impl Session {
    /// Clears any message left by a separate SQLite operation.
    pub(super) fn clear_denial(&self) {
        self.denied.lock().unwrap().take();
    }

    /// The authorizer's explanation of a failed statement, with SQLite's original code.
    pub(super) fn failure(&self, error: rusqlite::Error) -> Error {
        let mut failure = Error::from(error);
        if failure.code == Some(23) {
            if let Some(message) = self.denied.lock().unwrap().take() {
                failure.message = message;
            }
        }
        failure
    }

    /// Allows public SQL only while the engine agrees with the block's state.
    pub(super) fn connection(&self) -> Result<&Connection, Error> {
        if self.unusable.get() || self.managed.get() == self.db.is_autocommit() {
            return Err(Error::new("the transaction was aborted"));
        }
        Ok(&self.db)
    }

    /// Runs a private, uncached transaction command.
    fn control(&self, sql: &str) -> Result<(), Error> {
        self.control.store(true, Ordering::Relaxed);
        let result = self.db.execute_batch(sql);
        self.control.store(false, Ordering::Relaxed);
        Ok(result?)
    }

    /// Starts a block on this connection.
    pub fn begin(self: &Rc<Self>) -> Result<Rc<Block>, Error> {
        self.connection()?;
        if self.managed.get() {
            return Err(Error::new("a transaction is already active"));
        }
        self.control("BEGIN")?;
        self.managed.set(true);
        let (done, entered) = (Cell::new(false), Cell::new(false));
        Ok(Rc::new(Block { session: self.clone(), done, entered }))
    }
}

impl Block {
    /// A block can be entered only once, even through another name.
    pub fn enter(&self) -> bool {
        !self.done.get() && !self.entered.replace(true)
    }

    /// A failed commit leaves rollback to the caller.
    pub fn commit(&self) -> Result<(), Error> {
        if self.done.get() || !self.entered.get() {
            return Err(Error::new("transaction is not active"));
        }
        self.session.connection()?;
        self.session.control("COMMIT")?;
        self.done.set(true);
        self.session.managed.set(false);
        Ok(())
    }

    /// A failed rollback leaves the whole session unusable.
    pub fn rollback(&self) -> Result<(), Error> {
        if self.done.replace(true) {
            return Ok(());
        }
        self.session.managed.set(false);
        if self.session.db.is_autocommit() {
            return Ok(());
        }
        let result = self.session.control("ROLLBACK");
        self.session.unusable.set(result.is_err());
        result
    }
}

impl Drop for Block {
    fn drop(&mut self) {
        let _ = self.rollback();
    }
}
