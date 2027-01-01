//! Values where another type is wanted that they fit into.

use crate::check::checker::Checker;
use crate::check::values::calls::written_in;
use crate::program::{Expr, ExprKind};
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// The conversion at a place that takes a value, including the value inside an option.
    pub fn fit(&mut self, value: Expr, wanted: &Type) -> Expr {
        if value.ty == *wanted {
            return value;
        }

        if let Type::Own(inner) = wanted {
            if self.is_below(&value.ty, inner) {
                return self.no_place(&value, inner);
            }
            return owning(self.fit(value, inner));
        }
        if matches!((&value.ty, wanted), (Type::Iterator(_), Type::Iterator(_))) {
            return self.widen_iterator(value, wanted);
        }

        if let (Some(from), Some(to)) = (value.ty.template_item(), wanted.template_item()) {
            let from = from.clone();
            return self.convert_template(value, from, to);
        }

        let Type::Maybe(inner) = wanted else {
            let value = self.as_above(value, wanted);
            return self.as_function(value, wanted);
        };

        if let (Type::Function(_), Type::Function(_)) = (&value.ty, &**inner) {
            if value.ty != **inner && !matches!(value.kind, ExprKind::Closure(_)) {
                let span = value.span;
                let (kind, ty) = self.held_once("callback", value, |checker, one| {
                    fitted(checker.as_function(one, inner), wanted)
                });
                return Expr { kind, ty, span };
            }
        }

        if !matches!(value.ty, Type::Maybe(_)) {
            let value = self.fit(value, inner);
            return fitted(value, wanted);
        }

        self.fit_present(value, inner, wanted)
    }

    /// A value that may be `None`, with what is there otherwise as `inner`.
    fn fit_present(&mut self, value: Expr, inner: &Type, wanted: &Type) -> Expr {
        let span = value.span;
        let (kind, ty) = self.held_once("optional", value, |checker, one| {
            let present = checker.fit(known(one.clone()), inner);
            if !inner.takes(&present.ty) {
                return one;
            }

            let kind = ExprKind::IsNone { of: Box::new(one), is_not: true };
            let condition = Box::new(Expr { kind, ty: Type::Bool, span });
            let yes = Box::new(fitted(present, wanted));
            let no = Box::new(Expr { kind: ExprKind::Nothing, ty: wanted.clone(), span });
            let kind = ExprKind::Choice { condition, yes, no };
            Expr { kind, ty: wanted.clone(), span }
        });
        Expr { kind, ty, span }
    }
}

impl Checker {
    /// Whether an object is of a class below another one.
    pub fn is_below(&self, given: &Type, of: &Type) -> bool {
        if of.error_family().is_some() {
            let name = of.key().unwrap();
            return given != of
                && self.exception_name(given).is_some_and(|one| self.covers(name, &one));
        }
        let (Type::Class(given, _), Type::Class(of, _)) = (given, of) else { return false };
        given != of && self.is_kind_of(given, of)
    }

    /// Says that a place which has the object itself holds one of the very class.
    pub fn no_place(&mut self, value: &Expr, inner: &Type) -> Expr {
        let message =
            format!("`own {inner}` has just the size of {inner}, and this is {}", value.ty);
        self.wrong_type(value.span, message, "let it have a pointer", inner.to_string());
        self.broken_at(value.span)
    }

    /// An object as one of a class above, or as the member of a union that it is a kind of. Any other value as
    /// `wanted`.
    fn as_above(&mut self, value: Expr, wanted: &Type) -> Expr {
        let value = match self.member_above(&value.ty, wanted) {
            Some(member) => self.as_any(value, &member),
            None => value,
        };
        fitted(self.as_any(value, wanted), wanted)
    }

    /// The member of a union that an object is a kind of, where its own class is none of them.
    fn member_above(&self, given: &Type, wanted: &Type) -> Option<Type> {
        let (Type::Class(name, _), Some(union)) = (given, wanted.union()) else { return None };
        if union.members.contains(given) {
            return None;
        }
        let mut above = self.classes_above(&name.path).map(|one| self.own_type(one));
        above.find(|one| union.members.contains(one))
    }
}

impl Expr {
    /// The original optional argument when its present payload needs no conversion.
    pub(in crate::check::values) fn whole_option(self) -> Self {
        let ExprKind::Some(inner) = &self.kind else { return self };
        let ExprKind::Known(source) = &inner.kind else { return self };
        if source.ty != self.ty || &inner.ty != self.ty.bare() {
            return self;
        }

        let ExprKind::Some(inner) = self.kind else { unreachable!() };
        let ExprKind::Known(source) = inner.kind else { unreachable!() };
        *source
    }
}

/// The value as `wanted`, where an int stands for a float, and any value for one that may be `None`.
pub fn fitted(value: Expr, wanted: &Type) -> Expr {
    if let Type::Own(inner) = wanted {
        return owning(fitted(value, inner));
    }
    if let Some(union) = wanted.union() {
        if union.members.contains(&value.ty) {
            let (span, name) = (value.span, value.ty.tag());
            let kind = ExprKind::Variant { of: union.name.clone(), name, args: vec![value] };
            return Expr { kind, ty: wanted.clone(), span };
        }
        return value;
    }

    if let Type::Maybe(inner) = wanted {
        if matches!(value.kind, ExprKind::Nothing) {
            return Expr { ty: wanted.clone(), ..value };
        }

        let value = match value.ty {
            Type::Maybe(_) | Type::None | Type::Broken => return value,
            _ => fitted(value, inner),
        };
        if !inner.takes(&value.ty) {
            return value;
        }

        let span = value.span;
        return Expr { kind: ExprKind::Some(Box::new(value)), ty: wanted.clone(), span };
    }

    if let Type::Sized(size) = wanted {
        return written_in(value, *size);
    }
    if matches!(value.ty, Type::Sized(crate::types::Size::I64 | crate::types::Size::F64))
        && wanted == value.ty.widened()
    {
        return crate::check::values::widened(value);
    }

    if *wanted == Type::BigInt && value.ty == Type::Int {
        let span = value.span;
        let kind = ExprKind::Builtin { function: Function::BigInt, args: vec![value] };
        return Expr { kind, ty: Type::BigInt, span };
    }
    if *wanted != Type::Float || !matches!(value.ty, Type::Int | Type::BigInt) {
        return value;
    }

    let span = value.span;
    Expr { kind: ExprKind::ToFloat(Box::new(value)), ty: Type::Float, span }
}

/// The value where it is not `None`.
pub fn known(value: Expr) -> Expr {
    let Type::Maybe(inner) = &value.ty else { return value };

    let (ty, span) = ((**inner).clone(), value.span);
    Expr { kind: ExprKind::Known(Box::new(value)), ty, span }
}

/// A value that goes right into a list or a dict, without a pointer to it.
pub fn owning(value: Expr) -> Expr {
    let (ty, span) = (Type::Own(Box::new(value.ty.clone())), value.span);
    match value.ty {
        Type::Broken => value,
        _ => Expr { kind: ExprKind::Own(Box::new(value)), ty, span },
    }
}
