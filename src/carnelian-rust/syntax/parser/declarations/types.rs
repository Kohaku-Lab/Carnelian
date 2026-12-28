//! Types.

use crate::diagnostics::{Diagnostic, Kind as Wrong};
use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::TypeName;

impl Parser {
    /// Reads a type, with the types in its brackets.
    pub fn type_name(&mut self) -> Parsed<TypeName> {
        if self.is_word("None") {
            let message = "`None` stands behind another type; what gives nothing says nothing";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("how it is written", "int | None"));
        }
        let name = self.name("the type")?;

        let mut args = Vec::new();
        if self.eat_mark("[") {
            args = self.list("]", Self::type_name)?;
            self.need("]", "after the type in brackets")?;
        }

        let or_none = self.or_none()?;
        Ok(TypeName { name, args, or_none })
    }

    /// Reads `| None`, if it stands here.
    fn or_none(&mut self) -> Parsed<bool> {
        if !self.eat_mark("|") {
            return Ok(false);
        }

        if !self.eat_word("None") || self.is_mark("|") {
            let message = "a value has one type, and may be `None` instead";
            let wrong = Diagnostic::new(Wrong::Syntax, self.here().span, message);
            return self.fail(wrong.or("how it is written", "int | None"));
        }
        Ok(true)
    }
}
