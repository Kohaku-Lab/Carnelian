//! Types as they are written.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The type that was written.
    pub fn type_of(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;
        if name.text == "list" {
            return self.list_type(written);
        }

        let ty = match Type::named(&name.text) {
            Some(ty) => ty,
            None if self.classes.contains(&name.text) => Type::Class(name.text.clone()),
            None => {
                let known = self.classes.clone();
                let names = Type::NAMES.into_iter().chain(known.iter().map(String::as_str));
                let message = format!("there is no type `{}`", name.text);
                self.unknown(name.span, message, &name.text, names);
                return Type::Broken;
            }
        };

        if !written.args.is_empty() {
            self.wrong(Kind::Type, name.span, format!("`{ty}` has no type in brackets"));
        }
        ty
    }

    /// `list[item]`.
    fn list_type(&mut self, written: &tree::TypeName) -> Type {
        let [item] = written.args.as_slice() else {
            let message = "a list says what it holds".to_owned();
            self.wrong_type(written.name.span, message, "one type", "list[int]".to_owned());
            return Type::List(Box::new(Type::Broken));
        };

        Type::List(Box::new(self.type_of(item)))
    }
}
