//! The nicer ways to write what the plain way already says. Each can be left out, and nothing else changes.

use std::collections::HashSet;

use crate::form::inline::inline;
use crate::form::rust::Stmt;

/// Which of them a program gets.
#[derive(Clone, Copy, Debug)]
pub struct Nicer {
    /// A value that is used once stands where it is used.
    pub inline: bool,
}

impl Nicer {
    /// All but those that `CARNELIAN_PLAIN` names, with commas between them.
    pub fn chosen() -> Self {
        let without = std::env::var("CARNELIAN_PLAIN").unwrap_or_default();
        let has = |name: &str| !without.split(',').any(|one| one == name || one == "all");
        Self { inline: has("inline") }
    }

    /// Writes the lines of a function more nicely. `temporary` are the names that no program says.
    pub fn lines(self, lines: &mut Vec<Stmt>, temporary: &HashSet<String>) {
        if self.inline {
            inline(lines, temporary);
        }
    }
}
