//! What a file takes from Rust crates and from other files, and what it gives to Python.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Export, Import, Imported, Origin};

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
            let wrong =
                wrong.or("take them from the standard library", "from std.json import parse");
            let wrong = wrong.or("take them from a crate", "from rust.regex import Regex");
            return self
                .fail(wrong.or("take them from a file beside this one", "from .shop import Item"));
        };

        if self.is_word("import") {
            return self.missing_relative_module();
        }

        let mut path = vec![self.name("the crate or the file")?];
        while self.eat_mark(".") {
            path.push(self.name("the module")?);
        }
        if !self.eat_word("import") {
            return self.fail_here("`import` and names are missing here");
        }

        // What. Between brackets the names may stand on several lines, with a comma behind the last one.
        let has_brackets = self.eat_mark("(");
        let mut names = vec![self.imported()?];
        while self.eat_mark(",") {
            if has_brackets && self.is_mark(")") {
                break;
            }
            names.push(self.imported()?);
        }

        if has_brackets {
            self.need(")", "after the names")?;
        }
        self.end_line()?;
        Ok(Import { origin, path, names })
    }

    /// Reports `from . import name`, where the file name before `import` was left out.
    fn missing_relative_module(&mut self) -> Parsed<Import> {
        let next = self.tokens.get(self.at + 1).and_then(|one| match &one.kind {
            Kind::Word(text) => Some(text.as_str()),
            _ => None,
        });
        let module = next.unwrap_or("module");
        let message = "relative imports name the file before `import`";
        let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
        self.fail(
            wrong.or("name the file and what you take", format!("from .{module} import name")),
        )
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
        if self.is_mark("*") {
            let message = "importing `*` hides where each name comes from";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("name each item", "from .module import name"));
        }
        let name = self.name("what is taken")?;
        let alias = match self.eat_word("as") {
            true => Some(self.name("it here")?),
            false => None,
        };
        Ok(Imported { name, alias })
    }

    /// Whether a line begins here that gives names to Python. Alone, `export` is a name like any other.
    pub fn is_export(&self) -> bool {
        let next = self.tokens.get(self.at + 1).map(|one| &one.kind);
        self.is_word("export") && matches!(next, Some(Kind::Word(_)))
    }

    /// Reads `export names to python` with the end of its line. It stands above the declarations, of which
    /// there are `is_late` some already.
    pub fn export(&mut self, is_late: bool) -> Parsed<Export> {
        let span = self.step();
        if is_late {
            let message = "this stands at the top of a file, below what it takes from others";
            self.found.push(Diagnostic::new(Wrong::Syntax, span, message));
        }

        let next = self.tokens.get(self.at + 1).map(|one| &one.kind);
        if self.is_word("to") && matches!(next, Some(Kind::Word(word)) if word == "python") {
            return self.fail_here("the names of what Python may use are missing here");
        }
        let mut names = vec![self.name("what Python may use")?];
        while self.eat_mark(",") {
            names.push(self.name("what Python may use")?);
        }

        let here = self.here().span;
        if !self.eat_word("to") || !self.eat_word("python") {
            let all: Vec<&str> = names.iter().map(|one| one.text.as_str()).collect();
            let write = format!("export {} to python", all.join(", "));
            let message = "`to python` is missing here";
            let wrong = Diagnostic::new(Wrong::Syntax, here, message);
            return self.fail(wrong.or("say who may use it", &write));
        }

        let releases = match self.eat_mark("(") {
            true => Some(self.releases()?),
            false => None,
        };
        self.end_line()?;
        Ok(Export { names, releases })
    }

    /// Reads `release_gil=True)` behind `python(`.
    fn releases(&mut self) -> Parsed<bool> {
        let option = self.name("the option")?;
        if option.text != "release_gil" {
            let message = format!("`python` has no option `{}`", option.text);
            let wrong = Diagnostic::new(Wrong::Syntax, option.span, message);
            return self.fail(wrong.or("let others run meanwhile", "python(release_gil=True)"));
        }

        self.need("=", "after the option")?;
        let releases = self.eat_word("True");
        if !releases && !self.eat_word("False") {
            return self.fail_here("the option is `True` or `False`");
        }
        self.need(")", "after the option")?;
        Ok(releases)
    }
}
