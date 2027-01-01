//! Types as they are written.

mod iteration;
pub use iteration::has_yield;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::source::Span;
use crate::syntax::{tree, write_type};
use crate::types::Type;

impl Checker {
    /// The type that was written.
    pub fn type_of(&mut self, written: &tree::TypeName) -> Type {
        if written.is_view {
            let message =
                "only what a function gives is a `view`: `-> view T` or `-> list[view T]`";
            let own = tree::TypeName { is_view: false, ..written.clone() };
            let write = write_type(&own);
            self.wrong_type(written.name.span, message.to_owned(), "leave it out", write);
        }

        if written.is_own {
            let message =
                "`own` stands before a parameter, a result, a field, or what a list or a dict holds";
            let write = write_type(&tree::TypeName { is_own: false, ..written.clone() });
            self.wrong_type(written.name.span, message.to_owned(), "leave it out", write);
        }

        if self.ungrouped_errors(&written.args) {
            return Type::Broken;
        }
        let ty = self.bare_type(written);
        self.notes_written(&ty, written.name.span);
        match written.or_none {
            true => ty.or_none(),
            false => ty,
        }
    }

    /// Whether an error stands behind a function type without brackets, which is said.
    fn ungrouped_errors(&mut self, args: &[tree::TypeName]) -> bool {
        for pair in args.windows(2) {
            let [ty, next] = pair else { continue };
            let tree::TypeForm::Function { raises, grouped: false, .. } = &ty.form else {
                continue;
            };
            let name = &next.name.text;
            if raises.is_empty() || !self.is_error_name(name) {
                continue;
            }

            let write = format!("({}, {name})", write_type(ty));
            let message =
                "multiple errors in a type list need parentheses around the function type";
            self.wrong_type(next.name.span, message.to_owned(), "group the function type", write);
            return true;
        }
        false
    }

    /// The type that was written, without `| None` behind it.
    fn bare_type(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;
        match &written.form {
            tree::TypeForm::Named => self.named_type(written),
            tree::TypeForm::Union => self.union_type(written),
            tree::TypeForm::Any => self.any_type(written),
            tree::TypeForm::Iteration { raises, .. } => self.iterator_type(written, raises),
            tree::TypeForm::Function { gives, raises, .. } => {
                let errors = self.raised(raises);
                self.function_type(written, gives.as_deref(), errors)
            }

            tree::TypeForm::LeftOut => {
                let message = format!("nothing says what `{}` is", name.text);
                self.wrong_type(name.span, message, "say it", format!("{}: int", name.text));
                Type::Broken
            }
        }
    }

    /// A type that was written by its name.
    fn named_type(&mut self, written: &tree::TypeName) -> Type {
        let name = &written.name;
        if let Some(one) = self.open.get(&name.text) {
            return Type::Param(Box::new(one.clone()));
        }
        match name.text.as_str() {
            "list" => return self.list_type(written),
            "dict" => return self.dict_type(written),
            "set" => return self.set_type(written),
            "tuple" => return self.tuple_type(written),
            "Template" => return self.template_type(written),
            _ => {}
        }

        let ty = match Type::named(&name.text) {
            Some(ty) => ty,
            None if self.near_types.contains_key(&name.text) => self.near_types[&name.text].clone(),
            None if self.enums.contains_key(&self.full(&name.text)) => {
                self.own_type(&self.full(&name.text))
            }
            None if self.written_types.contains_key(&name.text) => {
                self.renamed_type(&name.text, name.span).unwrap_or(Type::Broken)
            }

            None if self.classes.contains(&self.full(&name.text)) => {
                return self.class_type(written);
            }
            None if self.traits.contains_key(&self.full(&name.text)) => {
                let message = format!("`{}` is a trait, and many types may have it", name.text);
                self.wrong_type(name.span, message, "say so", format!("any {}", name.text));
                return Type::Broken;
            }
            None if self.taken_type(&name.text).is_some() => {
                let path = self.taken_type(&name.text).unwrap_or_default().to_owned();
                return self.written_rust(&path, written);
            }

            None if self.missing_import(&name.text) => return Type::Broken,
            None => {
                self.no_type(name);
                return Type::Broken;
            }
        };

        if !written.args.is_empty() {
            self.wrong(Kind::Type, name.span, format!("`{ty}` has no type in brackets"));
        }
        ty
    }

    /// A class with the types in its brackets.
    fn class_type(&mut self, written: &tree::TypeName) -> Type {
        let name = self.full(&written.name.text);
        let open = self.open_classes.get(&name).cloned().unwrap_or_default();

        if open.len() != written.args.len() {
            let names: Vec<&str> = open.iter().map(|one| one.name.as_str()).collect();
            let own = &written.name.text;
            match open.is_empty() {
                true => {
                    let message = format!("`{own}` has no type in brackets");
                    self.wrong(Kind::Type, written.name.span, message);
                }

                false => {
                    let message = format!("`{own}` says what it is made for");
                    let write = format!("{own}[{}]", names.join(", "));
                    self.wrong_type(written.name.span, message, "in brackets", write);
                }
            }

            return Type::Broken;
        }

        let class = self.class_names[&name].clone();
        let args = written.args.iter().map(|arg| {
            let ty = self.type_of(arg);
            self.can_keep(&ty, arg.name.span);
            self.can_leave(&ty, arg.name.span);
            ty
        });
        Type::Class(class, args.collect())
    }

    /// Says that there is no type of this name.
    fn no_type(&mut self, name: &tree::Name) {
        let known = [("i64", "int"), ("f64", "float"), ("i128", "int"), ("isize", "int")];
        if let Some((_, own)) = known.iter().find(|(one, _)| *one == name.text) {
            let message = format!("`{}` is called {own} here", name.text);
            self.wrong_type(name.span, message, "write that", (*own).to_owned());
            return;
        }

        let own = self.classes.iter().chain(self.enums.keys());
        let others = self.written_types.keys().chain(self.taken.keys()).chain(self.near.keys());
        let known = own.chain(others).filter(|name| !name.contains("::"));
        let known: Vec<String> = known.cloned().collect();
        let names = Type::NAMES.into_iter().chain(known.iter().map(String::as_str));
        let message = format!("there is no type `{}`", name.text);
        self.unknown(name.span, message, &name.text, names);
    }

    /// `list[item]`.
    fn list_type(&mut self, written: &tree::TypeName) -> Type {
        let [item] = written.args.as_slice() else {
            let message = "a list says what it holds".to_owned();
            self.wrong_type(written.name.span, message, "one type", "list[int]".to_owned());
            return Type::List(Box::new(Type::Broken));
        };

        let ty = self.part_type(item);
        self.can_keep(ty.held(), item.name.span);
        self.can_leave(ty.held(), item.name.span);
        Type::List(Box::new(ty))
    }

    /// The type of what a list or a dict holds. An `own` stands there itself, without a pointer.
    pub fn part_type(&mut self, written: &tree::TypeName) -> Type {
        if !written.is_own {
            return self.type_of(written);
        }

        let ty = self.type_of(&tree::TypeName { is_own: false, ..written.clone() });
        self.can_be_own(written, &ty, &ty.to_string());
        let is_thing = matches!(ty, Type::Class(..) | Type::Rust(_)) || ty.can_be_own();
        if !is_thing && !ty.is_plain() && ty != Type::Broken {
            let message = format!("{ty} cannot stand in a list or a dict as `own` so far");
            self.wrong_type(written.name.span, message, "leave it out", ty.to_string());
        }

        // Without steps, everything stands there itself.
        match is_thing && ty.can_change() {
            true => Type::Own(Box::new(ty)),
            false => ty,
        }
    }

    /// `set[item]`.
    fn set_type(&mut self, written: &tree::TypeName) -> Type {
        let span = written.name.span;
        let [item] = written.args.as_slice() else {
            let message = "a set says what it holds".to_owned();
            self.wrong_type(span, message, "one type", "set[int]".to_owned());
            return Type::Broken;
        };

        let item = self.type_of(item);
        self.need_key(&item, span);
        Type::Set(Box::new(item))
    }

    /// `tuple[first, second]`.
    fn tuple_type(&mut self, written: &tree::TypeName) -> Type {
        if written.args.is_empty() {
            let message = "a tuple says what each of its values is".to_owned();
            self.wrong_type(written.name.span, message, "types", "tuple[int, str]".to_owned());
            return Type::Broken;
        }

        self.fits_in_tuple(written.args.len(), written.name.span);
        let parts = written.args.iter().map(|part| {
            let ty = self.type_of(part);
            self.can_keep(&ty, part.name.span);
            self.can_leave(&ty, part.name.span);
            ty
        });
        Type::Tuple(parts.collect())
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
        let (key, value) = (self.type_of(key), self.part_type(value));
        self.need_key(&key, span);
        self.can_keep(value.held(), place);
        self.can_leave(value.held(), place);
        Type::Dict(Box::new(key), Box::new(value))
    }

    /// Checks that values of a type can be keys, or in a set.
    pub fn need_key(&mut self, key: &Type, span: Span) {
        if !self.has_key(key) {
            let why = match key.bare() {
                Type::Tuple(_) | Type::Enum(_) => "something in it can change, or is a float",
                ty if ty.is_number() || matches!(ty, Type::Sized(_)) => {
                    "two that look equal may differ"
                }
                Type::Class(_, open) if !open.is_empty() => "it leaves a type open",
                Type::Class(..) => "nothing says how to find it there",
                ty if ty.can_change() => "it can change",
                _ => "nobody can find it there",
            };

            let message = format!("{key} cannot be a key or in a set, because {why}");
            match key.bare() {
                Type::Param(one) => {
                    let write = format!("[{}: Key]", one.name);
                    self.wrong_type(span, message, "say that it can be one", write);
                }

                Type::Class(_, open) if open.is_empty() => {
                    let write = "def __hash__(self) -> int:".to_owned();
                    self.wrong_type(span, message, "say it in the class", write);
                }
                _ => self.wrong(Kind::Type, span, message),
            }
        }
    }
}
