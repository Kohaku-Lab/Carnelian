//! Classes with their fields and methods.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::{Class, Function, Name, Param};

/// What a line of a class is.
enum Member {
    Field(Param),
    Method(Function),
    Nothing,
}

impl Parser {
    /// Reads a class behind its `class`. `marks` stand above it.
    pub fn class(&mut self, marks: Vec<Name>) -> Parsed<Class> {
        let name = self.name("the class")?;

        let mut base = None;
        if self.eat_mark("(") {
            base = Some(self.name("the class it is a kind of")?);
            self.need(")", "after the class it is a kind of")?;
        }

        self.begin_block("the class")?;
        let doc = self.doc()?;
        let mut class = Class { marks, name, base, doc, fields: Vec::new(), methods: Vec::new() };
        for line in self.lines(Self::member) {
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
            return Ok(Member::Method(self.function(Vec::new())?));
        }

        let member = match self.eat_word("pass") {
            true => Member::Nothing,
            false => Member::Field(self.param("the field")?),
        };

        self.end_line()?;
        Ok(member)
    }
}
