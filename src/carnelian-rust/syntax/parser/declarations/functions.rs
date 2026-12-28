//! Functions and their parameters.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Function, Mode, Name, Param, Receiver};

impl Parser {
    /// Reads a function behind its `def`. `marks` stand above it.
    pub fn function(&mut self, marks: Vec<Name>) -> Parsed<Function> {
        let name = self.name("the function")?;

        self.need("(", "after the name of the function")?;
        let receiver = self.receiver();
        let params = self.list(")", |parser| parser.param("the parameter"))?;
        self.need(")", "after the parameters")?;

        let gives = match self.eat_mark("->") {
            true => Some(self.type_name()?),
            false => None,
        };

        let mut raises = Vec::new();
        if self.eat_word("raises") {
            raises = self.list(":", |parser| parser.name("the error"))?;
        }

        self.begin_block("the function")?;
        let doc = self.doc()?;
        let body = match self.rust()? {
            Some(rust) => vec![rust],
            None => self.lines(Self::statement),
        };
        Ok(Function { marks, name, receiver, params, gives, raises, doc, body })
    }

    /// Reads `self` or `mutable self` and the comma behind it, if one stands here.
    fn receiver(&mut self) -> Option<Receiver> {
        let start = self.at;
        let mode = self.mode();

        if !self.eat_word("self") {
            self.at = start;
            return None;
        }

        let span = self.tokens[start].span.to(self.behind());
        self.eat_mark(",");
        Some(Receiver { mode, span })
    }

    /// Reads `mutable` or `take`, if one stands here.
    fn mode(&mut self) -> Mode {
        if self.eat_word("mutable") {
            Mode::Mutable
        } else if self.eat_word("take") {
            Mode::Take
        } else {
            Mode::Read
        }
    }

    /// Reads `name: type` or `name: type = default`. `what` is what it declares.
    pub fn param(&mut self, what: &str) -> Parsed<Param> {
        let mode = self.mode();
        let name = self.name(what)?;

        if !self.eat_mark(":") {
            let message = format!("{what} `{}` has no type", name.text);
            let wrong = Diagnostic::new(Wrong::Syntax, name.span, message);
            return self.fail(wrong.or("say what it is", format!("{}: int", name.text)));
        }
        let ty = self.type_name()?;

        let default = match self.eat_mark("=") {
            true => Some(self.value()?),
            false => None,
        };
        Ok(Param { mode, name, ty, default })
    }
}
