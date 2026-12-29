//! Parameters and fields, with their defaults.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Default, Expr, Mode, Param};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Parameters or fields; `what` is "parameters" or "fields". A call gives them in this order, unless an
    /// `__init__` makes the object: `is_made`.
    pub fn params(&mut self, written: &[tree::Param], what: &str, is_made: bool) -> Vec<Param> {
        let mut names = HashSet::new();
        let mut had_default = false;

        for param in written {
            let (name, span) = (&param.name.text, param.name.span);
            if !names.insert(name) {
                self.wrong(Kind::Name, span, format!("there are two {what} `{name}`"));
            }

            had_default |= param.default.is_some() && !is_made;
            if had_default && param.default.is_none() && param.passing == tree::Passing::Either {
                let message = format!("`{name}` comes after one with a default, and has none");
                self.wrong(Kind::Type, span, message);
            }
        }

        let is_field = what == "fields";
        written.iter().map(|one| self.param(one, is_field)).collect()
    }

    /// A parameter or a field with its type and its default.
    fn param(&mut self, param: &tree::Param, is_field: bool) -> Param {
        let (name, mode) = (param.name.text.clone(), param.mode);
        let passing = param.passing;
        if is_field && param.ty.name.text == "ClassVar" {
            let value = param.default.as_ref().map_or_else(|| "...".to_owned(), write_value);
            let message = format!("`{name}` is a class constant, which needs no `ClassVar`");
            let write = format!("{name} = {value}");
            self.wrong_type(param.ty.name.span, message, "leave out the type", write);

            return Param {
                mode,
                passing,
                name,
                boxed: false,
                ty: Type::Broken,
                is_open: false,
                default: None,
                span: Some(param.name.span),
            };
        }

        let ty = self.type_of(&param.ty);
        let ty = match passing {
            tree::Passing::Args => Type::List(Box::new(ty)),
            tree::Passing::Options => Type::Dict(Box::new(Type::Str), Box::new(ty)),
            _ => ty,
        };

        let is_open = matches!(ty.bare(), Type::Param(_));
        let default = param.default.as_ref().map(|value| {
            let at = if is_field { Some(param.name.span.start) } else { None };
            Default { value: self.default(&name, &ty, value, at), written: write_value(value) }
        });

        if is_field {
            self.can_be_field(&ty, param.ty.name.span);
            self.can_leave(&ty, param.ty.name.span);
        }
        if is_field && mode != Mode::Read {
            let message = "a field can always change with its object, so it needs no word";
            self.wrong(Kind::Type, param.name.span, message);
        } else if mode == Mode::Mutable {
            self.mutable(param, &ty);
        }

        Param {
            mode,
            passing,
            name,
            ty,
            is_open,
            boxed: false,
            default,
            span: Some(param.name.span),
        }
    }

    /// Checks that a `mutable` parameter can be one.
    fn mutable(&mut self, param: &tree::Param, ty: &Type) {
        let (name, span) = (&param.name.text, param.name.span);

        if let Type::Maybe(inner) = ty {
            let message = format!("`{name}` may be None, and cannot be `mutable` so far");
            let write = format!("mutable {name}: {inner}");
            self.wrong_type(span, message, "ask for it before the call", write);
        } else if !ty.can_change() && *ty != Type::Broken {
            let message =
                format!("a value of type {ty} never changes; a name only gets another one");
            self.wrong_type(span, message, "give the new one back", format!("-> {ty}:"));
        } else if param.default.is_some() {
            let message = format!("`{name}` is changed for the caller, and a default has none");
            self.wrong(Kind::Type, span, message);
        }
    }

    /// The value a parameter has when none is given.
    fn default(
        &mut self,
        name: &str,
        ty: &Type,
        value: &tree::Expr,
        field_at: Option<usize>,
    ) -> Expr {
        if !self.is_written_out(value) {
            if let Some((owner, at)) = self.checking_owner.clone() {
                if self.refused_class_const_ref(&owner, value, field_at.unwrap_or(at)) {
                    return self.broken_at(value.span);
                }
            }
            let message = "a default is written out, such as `10` or `\"\"`";
            self.wrong(Kind::Type, value.span, message);
            return self.broken_at(value.span);
        }

        self.expected(value, ty, |given| format!("`{name}` is {ty}, and this is {given}"))
    }
}

impl Checker {
    /// Whether a value stands there as it is, or has a name in the whole file.
    fn is_written_out(&self, value: &tree::Expr) -> bool {
        let is_written_out = |one: &tree::Expr| self.is_written_out(one);
        match &value.kind {
            tree::ExprKind::Int(_) | tree::ExprKind::Float(_) => true,
            tree::ExprKind::Text(_) | tree::ExprKind::Bytes(_) => true,
            tree::ExprKind::Bool(_) | tree::ExprKind::None => true,
            tree::ExprKind::Negate(inner) => is_written_out(inner),
            tree::ExprKind::Name(name) => self.is_const(name),
            tree::ExprKind::Attribute { of, .. } => {
                self.enum_named(of).is_some() || self.class_named(of).is_some()
            }

            tree::ExprKind::List(items)
            | tree::ExprKind::Tuple(items)
            | tree::ExprKind::Set(items) => items.iter().all(is_written_out),
            tree::ExprKind::Dict(entries) => {
                entries.iter().all(|(key, one)| is_written_out(key) && is_written_out(one))
            }

            tree::ExprKind::Call { callee, args } => {
                matches!(
                    &callee.kind,
                    tree::ExprKind::Name(name) if self.builtin_named(name) == Some(Function::Set)
                ) && args.is_empty()
            }
            _ => false,
        }
    }
}
