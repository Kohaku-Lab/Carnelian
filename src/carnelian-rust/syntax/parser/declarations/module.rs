//! A whole file.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::SourceFile;
use crate::syntax::lexer::{header, lex};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Import, Item, Module, Name};

/// Read imports without parsing any declarations or function bodies.
pub fn imports(text: &str) -> Vec<Import> {
    let mut parser = Parser { tokens: header(text), at: 0, found: Vec::new() };
    let mut imports = Vec::new();
    let _ = parser.doc();

    while parser.is_import() || parser.is_export() {
        if parser.is_import() {
            let Ok(import) = parser.import(false) else { break };
            imports.push(import);
        } else if parser.export(false).is_err() {
            break;
        }
    }
    imports
}

/// The tree of a file, and everything that is wrong with its form.
pub fn parse(file: &SourceFile) -> (Module, Vec<Diagnostic>) {
    let (tokens, found) = lex(&file.text);
    let mut parser = Parser { tokens, at: 0, found };

    let doc = parser.doc().unwrap_or(None);

    // What it takes from others, what it gives to Python, and the declarations, one after the other.
    let (mut imports, mut exports, mut items) = (Vec::new(), Vec::new(), Vec::new());
    while parser.here().kind != Kind::End {
        let start = parser.at;
        let is_late = !items.is_empty();
        let read = match () {
            () if parser.is_import() => parser.import(is_late).map(|one| imports.push(one)),
            () if parser.is_export() => parser.export(is_late).map(|one| exports.push(one)),
            () => parser.declaration().map(|one| items.push(one)),
        };

        if read.is_err() {
            parser.recover(start);
        }
    }

    // The mistakes of the lexer and the parser, in the order of the file.
    parser.found.sort_by_key(|one| one.span.start);

    (Module { doc, imports, exports, items }, parser.found)
}

impl Parser {
    /// Reads one declaration.
    fn declaration(&mut self) -> Parsed<Item> {
        let (derives, decorators) = self.marks()?;
        if !decorators.is_empty() {
            if !derives.is_empty() || !self.starts_def() {
                return self.fail_here("a decorator wraps a function; write `def` below it");
            }
            let mut function = self.function()?;
            function.decorators = decorators;
            return Ok(Item::Function(function));
        }

        for (word, is_struct) in [("class", false), ("struct", true)] {
            if self.eat_word(word) {
                return Ok(Item::Class(self.class(derives, is_struct)?));
            }
        }

        if self.eat_word("enum") {
            return Ok(Item::Enum(self.enumeration(derives)?));
        }
        if let (Some(first), true) = (derives.first(), self.starts_def()) {
            let message = "`@derive` stands above a class, a struct or an enum";
            return self.fail(Diagnostic::new(Wrong::Syntax, first.span, message));
        }

        if self.starts_def() {
            return Ok(Item::Function(self.function()?));
        }
        if derives.is_empty() && self.eat_word("trait") {
            return Ok(Item::Trait(self.contract()?));
        }

        if derives.is_empty() && self.eat_word("implement") {
            return Ok(Item::Implement(self.implement()?));
        }
        if derives.is_empty() {
            if let Some(item) = self.named_for_all()? {
                return Ok(item);
            }
        }

        match self.here().kind {
            _ if !derives.is_empty() => {
                self.fail_here("`@derive` stands above a class, a struct or an enum")
            }
            Kind::Indent => self.fail_here("this line is deeper than the one above it"),
            _ => self
                .fail_here("a file is made of `def name(...):`, `class Name:` and `name = value`"),
        }
    }

    /// Reads `@derive(...)` or the names of the functions wrapping this declaration.
    fn marks(&mut self) -> Parsed<(Vec<Name>, Vec<Name>)> {
        let (mut found, mut decorators) = (Vec::new(), Vec::new());
        while self.eat_mark("@") {
            let mark = self.name("the mark")?;
            if mark.text != "derive" {
                let is_other =
                    ["python", "staticmethod", "classmethod"].contains(&mark.text.as_str());

                if is_other || self.here().kind != Kind::Newline {
                    self.no_mark(&mark);
                } else {
                    decorators.push(mark);
                    self.end_line()?;
                }
                continue;
            }

            self.need("(", "after `@derive`")?;
            found.extend(self.list(")", |parser| parser.name("the trait"))?);
            self.need(")", "after the traits")?;
            self.end_line()?;
        }
        Ok((found, decorators))
    }

    /// Says that there is no such mark, and goes on below it.
    fn no_mark(&mut self, mark: &Name) {
        while !matches!(self.here().kind, Kind::Newline | Kind::End) {
            self.step();
        }
        self.eat(&Kind::Newline);

        let mut wrong =
            Diagnostic::new(Wrong::Syntax, mark.span, format!("there is no `@{}`", mark.text));
        if matches!(mark.text.as_str(), "staticmethod" | "classmethod") {
            let message = format!("`@{}` stands above a method of a class or an enum", mark.text);
            wrong = Diagnostic::new(Wrong::Syntax, mark.span, message);
        } else if mark.text == "python" {
            // The name that the mark was for.
            let mut words = self.tokens[self.at..].iter().map(|one| &one.kind).skip_while(|kind| {
                !matches!(kind, Kind::Word(word) if ["def", "async", "class", "struct", "enum"].contains(&word.as_str()))
            });

            let name = match words.nth(1) {
                Some(Kind::Word(name)) => name.clone(),
                _ => "name".to_owned(),
            };
            let write = format!("export {name} to python");
            wrong = wrong.or("name at the top of the file what Python may use", &write);
        }
        self.found.push(wrong);
    }
}
