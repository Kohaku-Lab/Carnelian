//! Lines that go another way when something fails, or when they are over: `try` and `with`.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Handler, StmtKind, WithItem};

impl Parser {
    /// Reads the rest of a `try`, with every `except`, `else` and `finally`.
    pub fn trying(&mut self) -> Parsed<StmtKind> {
        let start = self.behind();
        let body = self.block("`try`")?;

        let mut handlers = Vec::new();
        while self.eat_word("except") {
            handlers.push(self.handler()?);
        }
        let otherwise = match self.eat_word("else") {
            true => self.block("`else`")?,
            false => Vec::new(),
        };
        let finally = match self.eat_word("finally") {
            true => self.block("`finally`")?,
            false => Vec::new(),
        };

        // It has to be there for something.
        if handlers.is_empty() && (finally.is_empty() || !otherwise.is_empty()) {
            let message = "this `try` does not say what happens when something fails";
            let wrong = Diagnostic::new(Wrong::Syntax, start, message);
            return self.fail(wrong.or("say it for an error", "except IoError as error:"));
        }
        Ok(StmtKind::Try { body, handlers, otherwise, finally })
    }

    /// Reads the rest of an `except`.
    fn handler(&mut self) -> Parsed<Handler> {
        if self.is_mark(":") {
            let message = "`except` says which errors it is for";
            let wrong = Diagnostic::new(Wrong::Syntax, self.behind(), message);
            return self.fail(wrong.or("name them", "except IoError as error:"));
        }

        let errors = match self.eat_mark("(") {
            true => {
                let errors = self.list(")", |parser| parser.name("the error"))?;
                self.need(")", "after the errors")?;
                errors
            }
            false => vec![self.name("the error")?],
        };

        let name = match self.eat_word("as") {
            true => Some(self.name("the error here")?),
            false => None,
        };
        Ok(Handler { errors, name, body: self.block("`except`")? })
    }

    /// Reads the rest of `with value as name:`.
    pub fn with(&mut self) -> Parsed<StmtKind> {
        let mut items = vec![self.with_item()?];
        while self.eat_mark(",") {
            items.push(self.with_item()?);
        }
        Ok(StmtKind::With { items, body: self.block("`with`")? })
    }

    /// Reads `value as name`.
    fn with_item(&mut self) -> Parsed<WithItem> {
        let value = self.value()?;
        let name = match self.eat_word("as") {
            true => Some(self.name("what is used")?),
            false => None,
        };
        Ok(WithItem { value, name })
    }
}
