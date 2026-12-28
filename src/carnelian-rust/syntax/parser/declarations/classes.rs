//! Classes and their fields.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Class, Param};

impl Parser {
    /// Reads a class behind its `class`.
    pub fn class(&mut self) -> Parsed<Class> {
        let name = self.name("the class")?;
        let lines = self.block_of("the class", Self::field)?;

        Ok(Class { name, fields: lines.into_iter().flatten().collect() })
    }

    /// Reads a line of a class: a field, or `pass`.
    fn field(&mut self) -> Parsed<Option<Param>> {
        if self.is_word("def") {
            return self.fail_here("a class holds fields, `name: type`, and no functions yet");
        }

        let field = match self.eat_word("pass") {
            true => None,
            false => Some(self.param("the field")?),
        };

        self.end_line()?;
        Ok(field)
    }
}
