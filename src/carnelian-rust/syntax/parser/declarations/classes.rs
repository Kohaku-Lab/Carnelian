//! Classes with their fields and methods.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Class, Function, Param};

/// What a line of a class is.
enum Member {
    Field(Param),
    Method(Function),
    Nothing,
}

impl Parser {
    /// Reads a class behind its `class`.
    pub fn class(&mut self) -> Parsed<Class> {
        let name = self.name("the class")?;

        let mut base = None;
        if self.eat_mark("(") {
            base = Some(self.name("the class it is a kind of")?);
            self.need(")", "after the class it is a kind of")?;
        }

        let mut class = Class { name, base, fields: Vec::new(), methods: Vec::new() };
        for line in self.block_of("the class", Self::member)? {
            match line {
                Member::Field(field) => class.fields.push(field),
                Member::Method(method) => class.methods.push(method),
                Member::Nothing => {}
            }
        }
        Ok(class)
    }

    /// Reads a field, a method or `pass`.
    fn member(&mut self) -> Parsed<Member> {
        if self.eat_word("def") {
            return Ok(Member::Method(self.function()?));
        }

        let member = match self.eat_word("pass") {
            true => Member::Nothing,
            false => Member::Field(self.param("the field")?),
        };

        self.end_line()?;
        Ok(member)
    }
}
