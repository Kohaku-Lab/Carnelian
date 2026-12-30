//! The nicer ways to write what the plain way already says. Each can be left out, and nothing else changes.

use std::collections::HashSet;

use crate::form::cases::{cases, choices};
use crate::form::inline::{inline, leftover, naming};
use crate::form::labels::labels;
use crate::form::last::last;
use crate::form::loops::{gathering, heads, walking, Sources};
use crate::form::plain::Places;
use crate::form::questions::{asking, closing, handing, Known};
use crate::form::rust::Stmt;
use crate::homes::Homes;
use crate::steps::Body;

/// Which of them a program gets.
#[derive(Clone, Copy, Debug)]
pub struct Nicer {
    /// Loops ask for what they go through, and say in their heads what they ask first.
    pub loops: bool,
    /// A read and write can share a place.
    pub updates: bool,
    /// A value that is used once stands where it is used.
    pub inline: bool,
    /// A list is sorted where it is, unless lines of the program run meanwhile.
    pub sorts: bool,
    /// A call that may fail has a `?` where the caller gets its error.
    pub questions: bool,
    /// Cases that are tried one after the other are an `if` or a `match`.
    pub cases: bool,
    /// What a function gives at its end stands there without `return`.
    pub last: bool,
    /// A way out of the innermost loop has no label.
    pub labels: bool,
    /// A constructor that only fills the fields builds the data directly.
    pub constructors: bool,
}

impl Nicer {
    /// All but those that `CARNELIAN_PLAIN` names, with commas between them.
    pub fn chosen() -> Self {
        let without = std::env::var("CARNELIAN_PLAIN").unwrap_or_default();
        let has = |name: &str| !without.split(',').any(|one| one == name || one == "all");

        Self {
            loops: has("loops"),
            inline: has("inline"),
            sorts: has("sorts"),
            questions: has("questions"),
            cases: has("cases"),
            last: has("last"),
            labels: has("labels"),
            constructors: has("constructors"),
            updates: has("updates"),
        }
    }

    /// The loops that ask for what they go through.
    pub fn sources(self, body: &Body, homes: &Homes) -> Sources {
        if self.loops {
            Sources::new(body, homes)
        } else {
            Sources::default()
        }
    }

    /// Writes the lines of a function more nicely. `temporary` are the names that no program says.
    pub fn lines(
        self,
        lines: &mut Vec<Stmt>,
        temporary: &HashSet<String>,
        known: &Known,
        places: Places,
    ) {
        if self.questions {
            closing(lines, known);
            asking(lines, known);
        }
        if self.loops {
            heads(lines);
        }
        if self.inline {
            inline(lines, temporary, places);
        }

        // What a case asks stands in one line now, and what it does may still become shorter.
        if self.cases {
            choices(lines);
            cases(lines);
            if self.inline {
                naming(lines, temporary);
                inline(lines, temporary, places);
            }
        }

        // What a loop asks may stand in one line only now.
        if self.loops {
            heads(lines);
        }

        if self.inline {
            naming(lines, temporary);
        }
        if self.loops {
            walking(lines);
            gathering(lines);
        }
        if self.inline {
            leftover(lines, temporary);
            inline(lines, temporary, places);
            naming(lines, temporary);
        }

        if self.questions {
            handing(lines, known);
        }
        if self.last {
            last(lines);
        }
        if self.labels {
            labels(lines);
        }
    }
}
