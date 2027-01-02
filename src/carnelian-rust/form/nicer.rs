//! The nicer ways to write what the plain way already says. Each can be left out, and nothing else changes.

use std::collections::HashSet;

use crate::form::cases::{cases, choices, narrow};
use crate::form::inline::{inline, leftover, naming, When};
use crate::form::labels::labels;
use crate::form::last::last;
use crate::form::loops::{gathering, heads, walking, Sources};
use crate::form::plain::{Places, Plain};
use crate::form::questions::{asking, closing, handing, Known};
use crate::form::rust::Stmt;
use crate::form::tidy::{
    borrows, called, last_blocks, names, nothing, owned, same_names, sorting, texts, values,
};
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
    /// Nothing has a name that is there for a while only.
    pub names: bool,
    /// What the program gives no name has one that says what it is.
    pub called: bool,
    /// An object that several lines read is opened once.
    pub borrows: bool,
    /// No value says something twice.
    pub values: bool,
    /// Texts stand in the templates that say them.
    pub texts: bool,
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
            updates: has("updates"),
            inline: has("inline"),
            sorts: has("sorts"),
            names: has("names"),
            called: has("called"),
            borrows: has("borrows"),
            values: has("values"),
            texts: has("texts"),

            questions: has("questions"),
            cases: has("cases"),
            last: has("last"),
            labels: has("labels"),
            constructors: has("constructors"),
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
        plain: &mut Plain,
        function: &crate::program::Function,
    ) {
        if self.questions {
            closing(lines, known);
            asking(lines, known);
        }
        self.in_heads(lines);
        if self.inline {
            inline(lines, temporary, plain, When::Early);
        }

        if self.values {
            owned(lines, temporary);
        }
        self.in_cases(lines, temporary, plain, function);
        self.through(lines, temporary, places, known, plain);
        if self.inline {
            leftover(lines, temporary);
            inline(lines, temporary, plain, When::Early);
            naming(lines, temporary);
        }
        self.shorter(lines, temporary, known, plain);

        if self.questions {
            handing(lines, known);
        }
        if self.last {
            last(lines);
        }
        if self.labels {
            labels(lines);
        }

        if self.loops {
            crate::form::loops::slices(lines, known, plain);
        }
        if self.called {
            called(lines, plain);
        }
        if self.names {
            same_names(lines);
        }
    }

    /// Puts more where it is used, now that no step looks for it in a line of its own.
    fn settled(
        self,
        lines: &mut Vec<Stmt>,
        temporary: &HashSet<String>,
        known: &Known,
        plain: &Plain,
    ) {
        inline(lines, temporary, plain, When::Late);
        if self.values {
            values(lines, known);
        }
        if self.texts {
            texts(lines, known);
        }
    }

    /// What a loop asks first stands in its head, if that is in one line by now.
    fn in_heads(self, lines: &mut Vec<Stmt>) {
        if self.loops {
            heads(lines);
        }
    }

    /// What a case asks stands in one line now, and what it does may still become shorter.
    fn in_cases(
        self,
        lines: &mut Vec<Stmt>,
        temporary: &HashSet<String>,
        plain: &mut Plain,
        function: &crate::program::Function,
    ) {
        if !self.cases {
            return;
        }

        choices(lines);
        cases(lines, &function.body);
        let once = crate::form::inline::said_once(lines, temporary);
        narrow(lines, &once, plain);
        if self.inline {
            naming(lines, temporary);
            inline(lines, temporary, plain, When::Early);
        }
    }

    /// The loops, and the lists that they make or bring into order.
    fn through(
        self,
        lines: &mut Vec<Stmt>,
        temporary: &HashSet<String>,
        places: Places,
        known: &Known,
        plain: &mut Plain,
    ) {
        let mut copied = |span| plain.collected_slice(span);
        self.in_heads(lines);
        if self.inline {
            naming(lines, temporary);
        }
        if self.loops {
            walking(lines);
            gathering(lines, &known.copyable_lists, &mut copied);
        }

        if self.names {
            names(lines, temporary, places);
            self.in_heads(lines);
        }
        if self.sorts {
            sorting(lines);
        }
        if self.loops {
            gathering(lines, &known.copyable_lists, &mut copied);
            crate::form::tidy::each_value(lines, &mut crate::form::loops::once);
        }
    }

    /// Leaves out what says nothing, now that everything has its place.
    fn shorter(
        self,
        lines: &mut Vec<Stmt>,
        temporary: &HashSet<String>,
        known: &Known,
        plain: &Plain,
    ) {
        let places = plain.places;
        if self.names {
            names(lines, temporary, places);
            nothing(lines, temporary, &known.typed);
        }

        if self.borrows {
            borrows(lines, temporary);
        }
        if self.names && self.inline {
            inline(lines, temporary, plain, When::Early);
            names(lines, temporary, places);
        }

        if self.values {
            values(lines, known);
        }
        self.in_heads(lines);
        if self.values {
            values(lines, known);
        }

        if self.texts {
            texts(lines, known);
        }
        if self.values {
            last_blocks(lines);
        }
        if self.inline {
            self.settled(lines, temporary, known, plain);
        }
    }
}
