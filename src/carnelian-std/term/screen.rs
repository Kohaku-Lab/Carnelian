//! One raw keyboard reader per terminal, with an optional alternate screen.

use std::cell::RefCell;
use std::io::{self, IsTerminal};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use crossterm::terminal;

use super::display;
use super::keys::{self, Key};

static OWNER: Mutex<()> = Mutex::new(());
thread_local! {
    static SCREEN: RefCell<Option<Screen>> = const { RefCell::new(None) };
}

/// The terminal settings changed by this session.
struct Mode {
    raw: bool,
    alternate: bool,
    closed: AtomicBool,
}

impl Mode {
    /// Enters raw mode and optionally switches screens.
    fn start(screen: bool) -> io::Result<Self> {
        let raw = io::stdin().is_terminal() && !terminal::is_raw_mode_enabled()?;
        if raw {
            terminal::enable_raw_mode()?;
        }

        let mode =
            Self { raw, alternate: screen && display::enabled(), closed: AtomicBool::new(false) };
        if mode.alternate {
            display::open()?;
        }
        Ok(mode)
    }

    /// Restores the terminal before leaving the screen or handling Ctrl+C.
    fn close(&self) {
        if self.closed.swap(true, Ordering::AcqRel) {
            return;
        }
        if self.raw {
            let _ = terminal::disable_raw_mode();
        }
        if self.alternate {
            display::close();
        }
    }

    /// Gets a key, handling Ctrl+C even during animation without input calls.
    fn next(&self, timeout: Option<Duration>) -> io::Result<Option<String>> {
        match keys::next(timeout)? {
            Some(Key::Text(text)) => Ok(Some(text)),
            None => Ok(None),
            Some(Key::Interrupt) => {
                self.close();
                #[cfg(feature = "signal")]
                if crate::signal::raw_interrupt() {
                    return Ok(None);
                }
                std::process::exit(130);
            }
        }
    }
}

impl Drop for Mode {
    /// Closes a standalone read or an unfinished session.
    fn drop(&mut self) {
        self.close();
    }
}

/// The screen and the keys typed while it is open.
struct Screen {
    _owner: MutexGuard<'static, ()>,
    mode: Arc<Mode>,
    reader: Option<JoinHandle<()>>,
    keys: Receiver<io::Result<String>>,
}

impl Screen {
    /// Opens the alternate screen and starts listening to the keyboard.
    fn start() -> io::Result<Self> {
        let owner = exclusive()?;
        let mode = Arc::new(Mode::start(true)?);
        let (tx, keys) = mpsc::channel();
        let mut screen = Self { _owner: owner, mode: mode.clone(), reader: None, keys };
        if !io::stdin().is_terminal() {
            return Ok(screen);
        }

        screen.reader = Some(thread::Builder::new().spawn(move || {
            while !mode.closed.load(Ordering::Acquire) {
                match mode.next(Some(Duration::from_millis(16))) {
                    Ok(None) => continue,
                    Ok(Some(text)) => {
                        let _ = tx.send(Ok(text));
                    }

                    Err(error) => {
                        let _ = tx.send(Err(error));
                        break;
                    }
                }
            }
        })?);
        Ok(screen)
    }

    /// Waits for a key, a timeout or an interrupt.
    fn next(&self, timeout: Option<Duration>) -> io::Result<Option<String>> {
        let received = match timeout {
            Some(timeout) => self.keys.recv_timeout(timeout),
            None => self.keys.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match received {
            Ok(result) => result.map(Some),
            Err(RecvTimeoutError::Timeout) => Ok(None),
            Err(_) if self.mode.closed.load(Ordering::Acquire) => Ok(None),
            Err(_) => Err(io::Error::other("terminal input stopped")),
        }
    }
}

impl Drop for Screen {
    /// Stops reading and restores the previous terminal.
    fn drop(&mut self) {
        self.mode.close();
        if let Some(reader) = self.reader.take() {
            let _ = reader.join();
        }
    }
}

/// Excludes simultaneous reads and nested screens.
fn exclusive() -> io::Result<MutexGuard<'static, ()>> {
    OWNER.try_lock().map_err(|_| io::Error::other("the terminal is already in use"))
}

/// Opens a screen for this thread.
pub fn enter() -> io::Result<()> {
    let screen = Screen::start()?;
    SCREEN.set(Some(screen));
    Ok(())
}

/// Closes this thread's screen.
pub fn leave() {
    SCREEN.take();
}

/// Reads within the current session or enables raw input for one key.
fn next(timeout: Option<Duration>) -> io::Result<Option<String>> {
    if !io::stdin().is_terminal() {
        return Err(io::Error::new(
            io::ErrorKind::NotConnected,
            "standard input is not a terminal",
        ));
    }

    SCREEN.with_borrow(|session| {
        if let Some(screen) = session {
            return screen.next(timeout);
        }
        let _owner = exclusive()?;
        Mode::start(false)?.next(timeout)
    })
}

/// Waits for one key.
pub fn read_key() -> io::Result<String> {
    next(None)?.ok_or_else(|| io::Error::from(io::ErrorKind::Interrupted))
}

/// Waits up to the given number of milliseconds for a key.
pub fn poll_key(timeout_ms: i64) -> io::Result<Option<String>> {
    next(Some(Duration::from_millis(timeout_ms as u64)))
}
