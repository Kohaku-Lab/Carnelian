//! Parameters and fields, with their defaults.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::program::{Default, Expr, ExprKind, Mode, Param};
use crate::source::Span;
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::Type;

/// An open parameter or a tuple with an open part is borrowed even when a call fills it with small values.
pub(super) fn borrowed_when_plain(ty: &Type) -> bool {
    match ty.bare() {
        Type::Param(_) => true,
        Type::Tuple(parts) => parts.iter().any(borrowed_when_plain),
        _ => false,
    }
}

impl Checker {
    /// Parameters or fields; `what` is "parameters" or "fields". A call gives them in this order, unless an
    /// `__init__` makes the object: `is_made`.
    pub fn params(&mut self, written: &[tree::Param], what: &str, is_made: bool) -> Vec<Param> {
        self.parameter_order(written, what, is_made);
        let is_field = what == "fields";
        written.iter().map(|one| self.param(one, is_field)).collect()
    }

    /// Parameter names are unique, and positional defaults form a suffix.
    pub fn parameter_order(&mut self, written: &[tree::Param], what: &str, is_made: bool) {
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
    }

    /// A parameter or a field with its type and its default.
    fn param(&mut self, param: &tree::Param, is_field: bool) -> Param {
        if is_field && param.ty.name.text == "ClassVar" {
            return self.refuse_class_var(param);
        }
        let (name, passing) = (param.name.text.clone(), param.passing);
        let is_whole = !is_field && passing == tree::Passing::Either;
        let (is_view, is_own) = (is_whole && param.ty.is_view, is_whole && param.ty.is_own);

        let mode = if is_own { Mode::Take } else { param.mode };
        let ty = match is_field && param.ty.is_own {
            true => self.part_type(&param.ty),
            false => self.param_type(param, is_view, is_own),
        };
        let ty = match passing {
            tree::Passing::Args => Type::List(Box::new(ty)),
            tree::Passing::Options => Type::Dict(Box::new(Type::Str), Box::new(ty)),
            _ => ty,
        };

        let is_open = borrowed_when_plain(&ty);
        let lends = matches!(&ty, Type::Param(one) if one.can.stays);
        let guard =
            mode == Mode::Mutable && matches!(&ty, Type::Rust(t) if t.borrows && t.can_change);
        let is_view = is_view || is_whole && !is_own && (lends || guard);
        let default = param.default.as_ref().map(|value| Default {
            value: self.default(&name, (ty.held(), param.ty.is_own), value),
            written: write_value(value),
        });

        if is_field {
            self.can_be_field(ty.held(), param.ty.name.span);
            self.can_leave(ty.held(), param.ty.name.span);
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
            is_view,
            boxed: false,
            default,
            span: Some(param.name.span),
        }
    }

    /// The type of a parameter that is `view` or `own`, or neither, once that fits it.
    fn param_type(&mut self, param: &tree::Param, is_view: bool, is_own: bool) -> Type {
        let ty = self.type_of(&tree::TypeName {
            is_view: param.ty.is_view && !is_view,
            is_own: param.ty.is_own && !is_own,
            ..param.ty.clone()
        });

        let name = &param.name.text;
        if is_view {
            self.can_be_lent(param, &ty);
        }
        if is_own {
            self.can_be_own(&param.ty, &ty, &format!("{name}: {ty}"));
        }

        if is_own && param.mode == Mode::Mutable {
            let message = "what is `own` may always change here, and the caller has it no more";
            let write = format!("{name}: own {ty}");
            self.wrong_type(param.name.span, message.to_owned(), "leave out `mutable`", write);
        }
        ty
    }

    /// Checks that `view` says something about a parameter: that something behind a pointer is lent.
    fn can_be_lent(&mut self, param: &tree::Param, ty: &Type) {
        let is_object = matches!(ty, Type::Class(name, _) if !name.is_error);
        let is_held = is_object
            || matches!(ty, Type::Iterator(_) | Type::List(_) | Type::Dict(..) | Type::Set(_));
        if is_held || *ty == Type::Broken || matches!(ty, Type::Rust(_)) && !ty.is_plain() {
            return;
        }

        let message = match ty {
            Type::Function(_) => format!("{} is already a handle", param.ty.name.text),
            Type::Str | Type::Bytes => format!("{ty} is only lent anyway"),
            ty if ty.is_plain() => format!("{ty} is so small that it is always copied"),
            ty => format!(
                "only a list, a dict, a set or what a crate has can be a `view`, and this is {ty}"
            ),
        };
        let write = format!("{}: {ty}", param.name.text);
        self.wrong_type(param.ty.name.span, message, "leave it out", write);
    }

    /// Checks that `own` says something about a type.
    pub fn can_be_own(&mut self, written: &tree::TypeName, ty: &Type, write: &str) {
        if matches!(ty.bare(), Type::Function(_)) {
            let message = format!("{} is already a handle", written.name.text);
            self.wrong_type(
                written.name.span,
                message,
                "leave out `own`",
                written.name.text.clone(),
            );
        }

        self.owns_objects |= matches!(ty.bare(), Type::Class(..));
        if ty.is_plain() && *ty != Type::Broken {
            let message = format!("{ty} is so small that it is always copied");
            self.wrong_type(written.name.span, message, "leave it out", write.to_owned());
        }
    }

    /// Refuses `ClassVar[...]` on a class field and suggests leaving out the type annotation.
    fn refuse_class_var(&mut self, param: &tree::Param) -> Param {
        let name = param.name.text.clone();
        let value = param.default.as_ref().map_or_else(|| "...".to_owned(), write_value);
        let message = format!("`{name}` is a class constant, which needs no `ClassVar`");
        let wrong = Diagnostic::new(Kind::Type, param.ty.name.span, message);
        let wrong = wrong.or("leave out the type", format!("{name} = {value}"));
        let between =
            param.default.as_ref().map(|one| Span::new(param.name.span.end, one.span.start));
        let edit =
            between.map(|span| Edit { changes: vec![(span, " = ".to_owned())], keeps: true });
        self.found.push(wrong.edit(edit));

        Param {
            mode: param.mode,
            passing: param.passing,
            name,
            is_view: false,
            boxed: false,
            ty: Type::Broken,
            is_open: false,
            default: None,
            span: Some(param.name.span),
        }
    }

    /// The same restrictions on an input without a named parameter declaration.
    pub fn mutable_input(&mut self, ty: &Type, span: Span) {
        if ty.hides_changes() {
            self.wrong(
                Kind::Type,
                span,
                format!("`{ty}` may be None and cannot be `mutable` here"),
            );
            return;
        }

        if !ty.can_observe_changes() && *ty != Type::Broken {
            self.wrong(
                Kind::Type,
                span,
                format!("a value of type {ty} never changes; leave out `mutable`"),
            );
        }
    }

    /// Checks that a `mutable` parameter can be one.
    pub fn mutable(&mut self, param: &tree::Param, ty: &Type) {
        let (name, span) = (&param.name.text, param.name.span);

        if matches!(ty.bare(), Type::Function(_)) {
            let message = "a function value is not mutable".to_owned();
            self.wrong_type(span, message, "leave out `mutable`", format!("{name}: {ty}"));
            return;
        }
        let is_none = |one: &tree::Expr| matches!(one.kind, tree::ExprKind::None);
        let needs_one = |one: &tree::Expr| !matches!(ty, Type::Maybe(_)) || !is_none(one);

        if ty.hides_changes() {
            let inner = ty.bare();
            let message = format!("`{name}` may be None, and cannot be `mutable` so far");
            let write = format!("mutable {name}: {inner}");
            self.wrong_type(span, message, "ask for it before the call", write);
        } else if !ty.can_observe_changes() && *ty != Type::Broken {
            let message =
                format!("a value of type {ty} never changes; a name only gets another one");

            self.wrong_type(span, message, "give the new one back", format!("-> {ty}:"));
        } else if param.default.as_ref().is_some_and(needs_one) {
            let message = format!("`{name}` is changed for the caller, and a default has none");
            let write = format!("mutable {name}: {ty}");
            self.wrong_type(span, message, "pass it from the caller", write);
        }
    }

    /// The value a parameter has when none is given, which is the parameter's own where it says so.
    fn default(&mut self, name: &str, (ty, is_own): (&Type, bool), value: &tree::Expr) -> Expr {
        if self.is_said(value.span) {
            return self.broken_at(value.span);
        }

        if let Some(function) = self.defaults.get(&value.span.start) {
            let kind = ExprKind::Call {
                is_async: false,
                returned: Vec::new(),
                function: function.clone(),
                types: Vec::new(),
                is_told: false,
                args: Vec::new(),
                lent: None,
                gives_own: is_own.then(|| Box::new(ty.clone())),
            };

            return Expr { kind, ty: ty.clone(), span: value.span };
        }

        self.expected(value, ty, |given| format!("`{name}` is {ty}, and this is {given}"))
    }
}
