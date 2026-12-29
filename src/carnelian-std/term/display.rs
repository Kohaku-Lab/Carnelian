//! Commands for the terminal attached to standard output.

use std::io::{self, stdout, IsTerminal};

use crossterm::cursor::{Hide, MoveTo, Show};
use crossterm::execute;
use crossterm::style::ResetColor;
use crossterm::terminal::{self, Clear, ClearType, EnterAlternateScreen, LeaveAlternateScreen};

/// Whether standard output accepts screen controls.
pub(super) fn enabled() -> bool {
    stdout().is_terminal() && std::env::var_os("TERM").is_none_or(|term| term != "dumb")
}

/// Terminal width and height, in character cells.
pub fn size() -> Option<(i64, i64)> {
    if !stdout().is_terminal() {
        return None;
    }
    let (width, height) = terminal::size().ok()?;
    (width > 0 && height > 0).then_some((width.into(), height.into()))
}

/// Moves to a one-based row and column.
pub fn move_to(row: i64, column: i64) -> io::Result<()> {
    if enabled() {
        execute!(stdout(), MoveTo((column - 1) as u16, (row - 1) as u16))?;
    }
    Ok(())
}

/// Clears the visible screen and returns to the top left.
pub fn clear_screen() -> io::Result<()> {
    if enabled() {
        execute!(stdout(), Clear(ClearType::All), MoveTo(0, 0))?;
    }
    Ok(())
}

/// Opens a blank alternate screen without a cursor.
pub(super) fn open() -> io::Result<()> {
    execute!(stdout(), EnterAlternateScreen, Hide, Clear(ClearType::All), MoveTo(0, 0))
}

/// Restores the previous screen and cursor.
pub(super) fn close() {
    let _ = execute!(stdout(), ResetColor, Show, LeaveAlternateScreen);
}
