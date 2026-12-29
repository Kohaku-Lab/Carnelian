//! A whole file.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::SourceFile;
use crate::syntax::lexer::lex;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Item, Module};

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

impl Parser {
    /// Reads one declaration.
    fn declaration(&mut self) -> Parsed<Item> {
        let (mut marks, mut derives) = (Vec::new(), Vec::new());
        while self.eat_mark("@") {
            let mark = self.name("the mark")?;
            if mark.text == "derive" {
                self.need("(", "after `@derive`")?;
                derives.extend(self.list(")", |parser| parser.name("the trait"))?);
                self.need(")", "after the traits")?;
            } else {
                marks.push(mark);
            }
            self.end_line()?;
        }

        for (word, is_struct) in [("class", false), ("struct", true)] {
            if self.eat_word(word) {
                return Ok(Item::Class(self.class(marks, derives, is_struct)?));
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
            return Ok(Item::Function(self.function(marks)?));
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
}
