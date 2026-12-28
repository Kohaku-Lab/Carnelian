//! Types as they are written.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// The type that was written.
    pub fn type_of(&mut self, written: &tree::TypeName) -> Type {
        let ty = self.bare_type(written);
        match written.or_none {
            true => ty.or_none(),
            false => ty,
        }
    }

    /// The type that was written, without `| None` behind it.
    fn bare_type(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;
        if name.text == "list" {
            return self.list_type(written);
        }
        if name.text == "dict" {
            return self.dict_type(written);
        }

        let ty = match Type::named(&name.text) {
            Some(ty) => ty,
            None if self.classes.contains(&name.text) => Type::Class(name.text.clone()),
            None if self.taken_type(&name.text).is_some() => {
                let ty = self.taken_type(&name.text).and_then(|path| self.rust_type(path));
                ty.unwrap_or(Type::Broken)
            }

            None => {
                let known: Vec<String> =
                    self.classes.iter().chain(self.taken.keys()).cloned().collect();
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

        let ty = self.type_of(item);
        self.can_keep(&ty, item.name.span);
        Type::List(Box::new(ty))
    }

    /// `dict[key, value]`.
    fn dict_type(&mut self, written: &tree::TypeName) -> Type {
        let span = written.name.span;
        let [key, value] = written.args.as_slice() else {
            let message = "a dict says what its keys and values are".to_owned();
            self.wrong_type(span, message, "two types", "dict[str, int]".to_owned());
            return Type::Broken;
        };

        let place = value.name.span;
        let (key, value) = (self.type_of(key), self.type_of(value));
        self.need_key(&key, span);
        self.can_keep(&value, place);
        Type::Dict(Box::new(key), Box::new(value))
    }

    /// Checks that values of a type can be keys.
    pub fn need_key(&mut self, key: &Type, span: Span) {
        if !key.is_key() {
            let message = format!("a key is int, str or bool, and this is {key}");
            self.wrong(Kind::Type, span, message);
        }
    }
}
