//! Types as they are written.

use crate::check::checker::Checker;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The type that was written.
    pub fn type_of(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;

        Type::named(&name.text).unwrap_or_else(|| {
            let message = format!("there is no type `{}`", name.text);
            self.unknown(name.span, message, &name.text, Type::NAMES.into_iter());
            Type::Broken
        })
    }
}
