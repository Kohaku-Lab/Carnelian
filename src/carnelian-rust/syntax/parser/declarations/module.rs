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
    /// Whether `name = value` or `name: type = value` stands here.
    fn is_value_for_all(&self) -> bool {
        let next = self.tokens.get(self.at + 1);
        next.is_some_and(|next| matches!(next.kind, Kind::Mark("=" | ":")))
    }

    /// Reads one declaration.
    fn declaration(&mut self) -> Parsed<Item> {
        let mut marks = Vec::new();
        while self.eat_mark("@") {
            marks.push(self.name("the mark")?);
            self.end_line()?;
        }

        if self.eat_word("def") {
            return Ok(Item::Function(self.function(marks)?));
        }
        if self.eat_word("class") {
            return Ok(Item::Class(self.class(marks)?));
        }

        match self.here().kind {
            _ if !marks.is_empty() => {
                self.fail_here("a mark stands above `def name(...):` or `class Name:`")
            }
            Kind::Word(_) if self.is_value_for_all() => {
                let message = "a file has no values of its own yet";
                let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
                self.fail(wrong.or("give it from a function", "def limit() -> int:"))
            }
            Kind::Indent => self.fail_here("this line is deeper than the one above it"),
            _ => self.fail_here("a file is made of `def name(...):` and `class Name:`"),
        }
    }
}
