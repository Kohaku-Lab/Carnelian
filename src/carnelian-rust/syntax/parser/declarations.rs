//! What stands at the left edge of a file.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::source::SourceFile;
use crate::syntax::lexer::lex;
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::token::Kind;
use crate::syntax::tree::{Function, Module, Param, TypeName};

/// The tree of a file, and everything that is wrong with its form.
pub fn parse(file: &SourceFile) -> (Module, Vec<Diagnostic>) {
    let (tokens, found) = lex(&file.text);
    let mut parser = Parser { tokens, at: 0, found };

    // The declarations, one after the other.
    let mut functions = Vec::new();
    while parser.here().kind != Kind::End {
        let start = parser.at;
        match parser.declaration() {
            Ok(function) => functions.push(function),
            Err(_) => parser.recover(start),
        }
    }

    // The mistakes of the lexer and the parser, in the order of the file.
    parser.found.sort_by_key(|one| one.span.start);

    (Module { functions }, parser.found)
}

impl Parser {
    /// Reads one declaration.
    fn declaration(&mut self) -> Parsed<Function> {
        if self.eat_word("def") {
            return self.function();
        }

        match self.here().kind {
            Kind::Indent => self.fail_here("this line is deeper than the one above it"),
            _ => self.fail_here("a file is made of functions: `def name(...):`"),
        }
    }

    /// Reads a function behind its `def`.
    fn function(&mut self) -> Parsed<Function> {
        let name = self.name("the function")?;

        self.need("(", "after the name of the function")?;
        let params = self.list(")", Self::param)?;
        self.need(")", "after the parameters")?;

        let gives = match self.eat_mark("->") {
            true => Some(self.type_name()?),
            false => None,
        };

        let body = self.block("the function")?;
        Ok(Function { name, params, gives, body })
    }

    /// Reads `name: type`.
    fn param(&mut self) -> Parsed<Param> {
        let name = self.name("the parameter")?;

        if !self.eat_mark(":") {
            let message = format!("the parameter `{}` has no type", name.text);
            let wrong = Diagnostic::new(Wrong::Syntax, name.span, message);
            return self.fail(wrong.or("say what it is", format!("{}: int", name.text)));
        }

        Ok(Param { name, ty: self.type_name()? })
    }

    /// Reads a type.
    fn type_name(&mut self) -> Parsed<TypeName> {
        Ok(TypeName { name: self.name("the type")? })
    }
}
