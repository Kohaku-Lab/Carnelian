//! Lines that go another way when something fails, or when they are over: `try` and `with`.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Handler, StmtKind, WithItem};
use crate::syntax::write_value;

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
            return self.fail(wrong.or("catch any error with", "except Exception:"));
        }
        if self.is_mark("*") {
            let message = "exception groups with `except*` are not supported yet";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("catch an error with", "except Exception as error:"));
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
        let grouped = self.grouped_contexts();
        if grouped {
            self.step();
        }

        let mut items = vec![self.with_item()?];
        while self.eat_mark(",") {
            if grouped && self.is_mark(")") {
                break;
            }
            items.push(self.with_item()?);
        }
        if grouped {
            self.need(")", "after the context managers")?;
        }
        Ok(StmtKind::With { items, body: self.block("`with`")? })
    }

    /// Reads `value as name`. What stands before `as` is one piece, or it stands in brackets: in
    /// `f() or raise as x` the last words would read as if they belonged together.
    fn with_item(&mut self) -> Parsed<WithItem> {
        let start = self.at;
        let value = self.value()?;
        let end = self.at;
        if !self.eat_word("as") {
            return Ok(WithItem { value, target: None });
        }
        let target = self.single_target()?;

        if !self.is_one_piece(start, end) {
            let name = write_value(&target.clone().place());
            let write = format!("({}) as {name}", write_value(&value));
            let message = format!("this reads as if `as {name}` belonged to the last word");
            let wrong = Diagnostic::new(Wrong::Syntax, value.span.to(target.span()), message);
            self.found.push(wrong.or("say what belongs together", &write));
        }
        Ok(WithItem { value, target: Some(target) })
    }

    /// Whether the tokens from `start` to `end` are a name, a call or something else without an operator
    /// around it.
    fn is_one_piece(&mut self, start: usize, end: usize) -> bool {
        let (here, found) = (std::mem::replace(&mut self.at, start), self.found.len());
        let is_piece = self.called().is_ok() && self.at == end;

        self.at = here;
        self.found.truncate(found);
        is_piece
    }
}
