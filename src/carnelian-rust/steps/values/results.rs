//! What a call gives, beside the value.

use crate::program::{Expr, ExprKind, Iteration};
use crate::steps::LentBy;
use crate::types::builtins::Method;
use crate::types::Type;

/// What a call gives itself, with no pointer to it, if it does.
pub fn gives_own(value: &Expr) -> Option<Type> {
    let own = match &value.kind {
        ExprKind::Iterate(Iteration::Default | Iteration::Next | Iteration::Optional, args)
            if args[0].ty.yields_owned() =>
        {
            return Some(value.ty.clone());
        }

        ExprKind::Method { method: Method::Pop | Method::PopOptional, of, .. }
            if of.ty.has_own_parts() =>
        {
            return Some(value.ty.clone());
        }
        ExprKind::Call { gives_own, .. } | ExprKind::CallMethod { gives_own, .. } => gives_own,
        ExprKind::CallStatic(one) => &one.gives_own,
        _ => &None,
    };
    own_result(own)
}

/// The function that only lends what a call gives, if it does.
pub fn lent_by(value: &Expr) -> Option<LentBy> {
    let (name, lent) = match &value.kind {
        ExprKind::Call { function, lent, .. } => (function, lent),
        ExprKind::CallMethod { name, lent, .. } => (name, lent),
        ExprKind::CallStatic(one) => (&one.name, &one.lent),
        _ => return None,
    };
    let name = name.rsplit('.').next().unwrap_or_default().to_owned();
    lent.as_ref().map(|lent| LentBy { name, is_list: lent.is_list })
}

/// What a function hands over, if `own` says anything about its result.
pub fn own_result(gives_own: &Option<Box<Type>>) -> Option<Type> {
    let ty = gives_own.as_deref()?;
    (ty.can_be_own() || matches!(ty, Type::Tuple(_))).then(|| ty.clone())
}
