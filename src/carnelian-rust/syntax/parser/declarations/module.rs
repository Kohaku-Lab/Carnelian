//! A whole file.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::SourceFile;
use crate::syntax::lexer::lex;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Class, Function, Item, Module, Name};

/// The tree of a file, and everything that is wrong with its form.
pub fn parse(file: &SourceFile) -> (Module, Vec<Diagnostic>) {
    let (tokens, found) = lex(&file.text);
    let mut parser = Parser { tokens, at: 0, found };

    let doc = parser.doc().unwrap_or(None);

    // What it takes from others, and the declarations, one after the other.
    let (mut imports, mut items) = (Vec::new(), Vec::new());
    while parser.here().kind != Kind::End {
        let start = parser.at;
        if parser.is_import() {
            match parser.import(!items.is_empty()) {
                Ok(import) => imports.push(import),
                Err(_) => parser.recover(start),
            }
            continue;
        }

        match parser.declaration() {
            Ok(item) => items.push(item),
            Err(_) => parser.recover(start),
        }
    }

    // The mistakes of the lexer and the parser, in the order of the file.
    parser.found.sort_by_key(|one| one.span.start);

    (Module { doc, imports, items }, parser.found)
}

/// What the lines with an `@` above a declaration say.
#[derive(Default)]
struct Marks {
    marks: Vec<Name>,
    /// The names in `@derive(...)`.
    derives: Vec<Name>,
    /// What `@python(release_gil=...)` says.
    releases: Option<bool>,
}

impl Parser {
    /// Reads one declaration.
    fn declaration(&mut self) -> Parsed<Item> {
        let Marks { marks, derives, releases } = self.marks()?;
        for (word, is_struct) in [("class", false), ("struct", true)] {
            if self.eat_word(word) {
                let class = self.class(marks, derives, is_struct)?;
                return Ok(Item::Class(Class { releases, ..class }));
            }
        }

        if self.eat_word("enum") {
            return Ok(Item::Enum(self.enumeration(marks, derives)?));
        }
        if let (Some(first), true) = (derives.first(), self.is_word("def")) {
            let message = "`@derive` stands above a class, a struct or an enum";
            return self.fail(Diagnostic::new(Wrong::Syntax, first.span, message));
        }

        if self.eat_word("def") {
            let function = self.function(marks)?;
            return Ok(Item::Function(Function { releases, ..function }));
        }
        if marks.is_empty() && self.eat_word("trait") {
            return Ok(Item::Trait(self.contract()?));
        }

        if marks.is_empty() && self.eat_word("implement") {
            return Ok(Item::Implement(self.implement()?));
        }
        if marks.is_empty() {
            if let Some(item) = self.named_for_all()? {
                return Ok(item);
            }
        }

        match self.here().kind {
            _ if !marks.is_empty() || !derives.is_empty() => {
                self.fail_here("a mark stands above `def name(...):` or `class Name:`")
            }
            Kind::Indent => self.fail_here("this line is deeper than the one above it"),
            _ => self
                .fail_here("a file is made of `def name(...):`, `class Name:` and `name = value`"),
        }
    }

    /// Reads the lines with an `@` above a declaration.
    fn marks(&mut self) -> Parsed<Marks> {
        let mut found = Marks::default();
        while self.eat_mark("@") {
            let mark = self.name("the mark")?;
            if mark.text == "derive" {
                self.need("(", "after `@derive`")?;
                found.derives.extend(self.list(")", |parser| parser.name("the trait"))?);
                self.need(")", "after the traits")?;
            } else {
                if mark.text == "python" && self.eat_mark("(") {
                    found.releases = Some(self.releases()?);
                }

                found.marks.push(mark);
            }

            self.end_line()?;
        }

        Ok(found)
    }

    /// Reads `release_gil=True)` behind `@python(`.
    fn releases(&mut self) -> Parsed<bool> {
        let option = self.name("the option")?;
        if option.text != "release_gil" {
            let message = format!("`@python` has no option `{}`", option.text);
            let wrong = Diagnostic::new(Wrong::Syntax, option.span, message);
            return self.fail(wrong.or("let others run meanwhile", "@python(release_gil=True)"));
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
