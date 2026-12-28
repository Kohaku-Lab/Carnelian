//! Types.

use crate::syntax::parser::cursor::{Parsed, Parser};
use crate::syntax::tree::TypeName;

impl Parser {
    /// Reads a type, with the types in its brackets.
    pub fn type_name(&mut self) -> Parsed<TypeName> {
        let name = self.name("the type")?;

        let mut args = Vec::new();
        if self.eat_mark("[") {
            args = self.list("]", Self::type_name)?;
            self.need("]", "after the type in brackets")?;
        }

        Ok(TypeName { name, args })
    }
}
