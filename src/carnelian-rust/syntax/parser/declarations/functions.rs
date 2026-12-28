//! Functions and their parameters.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Function, Param};

impl Parser {
    /// Reads a function behind its `def`.
    pub fn function(&mut self) -> Parsed<Function> {
        let name = self.name("the function")?;

        self.need("(", "after the name of the function")?;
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

        let body = self.block("the function")?;
        Ok(Function { name, params, gives, raises, body })
    }

    /// Reads `name: type` or `name: type = default`. `what` is what it declares.
    pub fn param(&mut self, what: &str) -> Parsed<Param> {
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
        Ok(Param { name, ty, default })
    }
}
