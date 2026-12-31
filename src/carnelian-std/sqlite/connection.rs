//! A connection and the single transaction shared by all its handles.

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use rusqlite::hooks::{AuthAction, AuthContext, Authorization};
use rusqlite::{Connection, OpenFlags};

use super::Error;

/// The connection and the transaction status expected by the application.
#[derive(Debug)]
pub struct Session {
    db: Connection,
    control: Arc<AtomicBool>,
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
    db.authorizer(Some(move |ctx: AuthContext<'_>| {
        use Authorization::{Allow, Deny};

        match ctx.action {
            AuthAction::Transaction { .. } if allowed.load(Ordering::Relaxed) => Allow,
            AuthAction::Transaction { .. } | AuthAction::Savepoint { .. } => Deny,
            AuthAction::Pragma { pragma_name, pragma_value: Some(_) } if protected(pragma_name) => {
                Deny
            }
            _ => Allow,
        }
    }))?;

    let (managed, unusable) = (Cell::new(false), Cell::new(false));
    Ok(Rc::new(Session { db, control, managed, unusable }))
}

/// Settings that would invalidate constraints, rollback or statement results.
fn protected(name: &str) -> bool {
    let settings = "foreign_keys count_changes journal_mode writable_schema \
                    ignore_check_constraints synchronous busy_timeout schema_version";
    settings.split_ascii_whitespace().any(|s| name.eq_ignore_ascii_case(s))
}

impl Session {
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
