//! Union members that a Python caller can distinguish without a conversion.

use crate::check::checker::Checker;
use crate::source::Span;
use crate::stdlib::python_value;
use crate::types::Type;

impl Checker {
    /// Checks that two different members never accept the same Python value.
    pub(super) fn separate(&mut self, members: &[Type], span: Span) -> bool {
        for (i, one) in members.iter().enumerate() {
            let Some(other) = members[..i].iter().find(|other| self.overlap(one, other)) else {
                continue;
            };
            let message = format!("Python cannot tell `{other}` and `{one}` apart here");
            self.wrong_type(
                span,
                message,
                "export separate functions, each with one type",
                one.to_string(),
            );
            return false;
        }
        true
    }

    /// Python dictionary keys and set items must stay distinct even under numerical equality.
    pub(super) fn separate_keys(&mut self, ty: &Type, span: Span) {
        let (Type::Dict(key, _) | Type::Set(key)) = ty else { return };
        let numeric = |ty: &&Type| match native(ty) {
            Type::Bool | Type::Int | Type::Float => true,
            Type::Class(name, _) => python_value(name).is_some_and(|(_, name)| name == "Decimal"),
            _ => false,
        };
        if key
            .has(&|ty| ty.union().is_some_and(|one| one.members.iter().filter(numeric).count() > 1))
        {
            let message = format!("Python can treat different `{key}` keys as equal");
            self.wrong_type(span, message, "use one numeric key type", "int".to_owned());
        }
    }

    /// Whether the projected types of these two members overlap in Python.
    fn overlap(&self, left: &Type, right: &Type) -> bool {
        let (left, right) = (native(left), native(right));
        match (left, right) {
            (Type::Class(a, _), Type::Class(b, _)) => {
                self.is_kind_of(a, b) || self.is_kind_of(b, a)
            }
            (Type::Enum(one), other) | (other, Type::Enum(one))
                if python_value(&one.name).is_some_and(|(_, name)| name == "JsonValue") =>
            {
                matches!(other, Type::Bool | Type::Int | Type::Float | Type::Str)
            }
            _ => left == right,
        }
    }
}

/// The scalar used by a Python caller, including fixed widths and distinct values.
fn native(ty: &Type) -> &Type {
    match ty {
        Type::Distinct(_, inner) => native(inner),
        Type::BigInt => &Type::Int,
        _ => ty.widened(),
    }
}
