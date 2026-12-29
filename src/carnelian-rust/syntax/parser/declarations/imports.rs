//! What a file takes from Rust crates and from other files.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Import, Imported, Origin};

impl Parser {
    /// Whether a line begins here that takes names from somewhere else.
    pub fn is_import(&self) -> bool {
        self.is_word("from") || self.is_word("import")
    }

    /// Reads `from path import names` with the end of its line. It stands above the declarations,
    /// of which there are `is_late` some already.
    pub fn import(&mut self, is_late: bool) -> Parsed<Import> {
        let span = self.here().span;
        if is_late {
            let message = "this stands at the top of a file";
            self.found.push(Diagnostic::new(Wrong::Syntax, span, message));
        }

        // Where from.
        let origin = match self.eat_word("from") {
            true => self.origin(),
            false => None,
        };

        let Some(origin) = origin else {
            let message =
                "a file takes names from the standard library, Rust crates or other files";
            let wrong = Diagnostic::new(Wrong::Syntax, span, message);
            let wrong = wrong
                .or("take them from the standard library", "from std.version.parts import Version");
            let wrong = wrong.or("take them from a crate", "from rust.regex import Regex");
            return self
                .fail(wrong.or("take them from a file beside this one", "from .shop import Item"));
        };

        let mut path = vec![self.name("the crate or the file")?];
        while self.eat_mark(".") {
            path.push(self.name("the module")?);
        }
        if !self.eat_word("import") {
            return self.fail_here("`import` and names are missing here");
        }

        // What.
        let mut names = vec![self.imported()?];
        while self.eat_mark(",") {
            names.push(self.imported()?);
        }
        self.end_line()?;
        Ok(Import { origin, path, names })
    }

    /// Reads `rust.`, `std.` or the points before the path of a file.
    fn origin(&mut self) -> Option<Origin> {
        if self.eat_word("rust") {
            return self.eat_mark(".").then_some(Origin::Rust);
        }

        if self.eat_word("std") {
            return self.eat_mark(".").then_some(Origin::Std);
        }

        let mut points = 0;
        loop {
            points += match () {
                () if self.eat_mark("...") => 3,
                () if self.eat_mark(".") => 1,
                () => break,
            };
        }
        (points > 0).then(|| Origin::Near(points - 1))
    }

    /// Reads `name as alias`.
    fn imported(&mut self) -> Parsed<Imported> {
        let name = self.name("what is taken")?;
        let alias = match self.eat_word("as") {
            true => Some(self.name("it here")?),
            false => None,
        };
        Ok(Imported { name, alias })
    }
}
