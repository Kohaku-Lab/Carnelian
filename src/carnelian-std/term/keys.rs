//! Keyboard input as characters and named keys.

use std::io;
use std::time::{Duration, Instant};

use crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};

/// A key a caller can read, or a request to interrupt the program.
#[derive(Debug, PartialEq)]
pub(super) enum Key {
    Text(String),
    Interrupt,
}

/// Gives the character as typed, or the name of a special key.
pub(super) fn key(event: KeyEvent) -> Option<Key> {
    if event.kind == KeyEventKind::Release {
        return None;
    }
    let ctrl = event.modifiers.contains(KeyModifiers::CONTROL);
    let name = match event.code {
        KeyCode::Char('c' | 'C') if ctrl => return Some(Key::Interrupt),
        KeyCode::Char(ch) if ctrl => format!("ctrl+{}", ch.to_ascii_lowercase()),
        KeyCode::Char(ch) => ch.to_string(),
        KeyCode::Enter => "enter".to_owned(),
        KeyCode::Esc => "esc".to_owned(),
        other => other.to_string().to_ascii_lowercase(),
    };
    Some(Key::Text(name))
}

/// Waits for a key press or repeat, skipping unrelated events within the same timeout.
pub(super) fn next(timeout: Option<Duration>) -> io::Result<Option<Key>> {
    let start = Instant::now();
    loop {
        if let Some(wait) = timeout {
            if !event::poll(wait.saturating_sub(start.elapsed()))? {
                return Ok(None);
            }
        }
        if let Event::Key(event) = event::read()? {
            if let Some(key) = key(event) {
                return Ok(Some(key));
            }
        }

        if timeout.is_some_and(|wait| start.elapsed() >= wait) {
            return Ok(None);
        }
    }
}
