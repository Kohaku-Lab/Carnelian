//! What a file takes from Rust crates.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Import, Imported};

impl Parser {
    /// Whether a line begins here that takes names from somewhere else.
    pub fn is_import(&self) -> bool {
        self.is_word("from") || self.is_word("import")
    }

    /// Reads `from rust.path import names` with the end of its line. It stands above the declarations,
    /// of which there are `is_late` some already.
    pub fn import(&mut self, is_late: bool) -> Parsed<Import> {
        let span = self.here().span;
        if is_late {
            let message = "this stands at the top of a file";
            self.found.push(Diagnostic::new(Wrong::Syntax, span, message));
        }

        if !self.eat_word("from") || !self.eat_word("rust") || !self.eat_mark(".") {
            let message = "a file can take names from Rust crates so far, and from nowhere else";
            let wrong = Diagnostic::new(Wrong::Syntax, span, message);
            return self.fail(wrong.or("how it is written", "from rust.regex import Regex"));
        }

        // Where from.
        let mut path = vec![self.name("the crate")?];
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
        Ok(Import { path, names })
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
