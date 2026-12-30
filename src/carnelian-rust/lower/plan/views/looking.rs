//! Which names can be a reference to something that stays where it is.

use crate::lower::plan::uses::Uses;
use crate::lower::plan::views::copies::Copies;
use crate::lower::plan::views::Views;
use crate::program::{Expr, ExprKind, Mode, Role, VarId};
use crate::types::builtins::Method;
use crate::types::Type;

/// Whether a variable can be a reference to what `value` is, which stays where it is.
pub fn can_look(value: &Expr, uses: &Uses, copies: &Copies, views: &Views) -> bool {
    let call = match &value.kind {
        ExprKind::Handled { call, .. } => call,
        _ => value,
    };
    let is_one = call.lends().is_some_and(|(lent, _)| !lent.is_list) || is_borrowed_expr(value);
    is_one && !value.ty.is_plain() && all_stay(value, uses, copies, views)
}

/// Whether `value` produces a borrowed view (`&str`, `&[T]`, `&V`, or `Option<&V>`) directly.
fn is_borrowed_expr(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Choice { .. } => value.ty == Type::Str,
        ExprKind::Slice { of, step: None, .. } => matches!(of.ty, Type::Str | Type::Bytes),
        ExprKind::Index { of, .. } => of.ty == Type::Str,
        ExprKind::Method { method: Method::Get, of, args } if matches!(of.ty, Type::Dict(..)) => {
            args.len() == 1 || !matches!(value.ty, Type::Maybe(_) | Type::Any(..))
        }

        ExprKind::Method {
            method:
                Method::Strip
                | Method::Lstrip
                | Method::Rstrip
                | Method::RemovePrefix
                | Method::RemoveSuffix,
            of,
            ..
        } => is_borrowable_slice(value, of),
        _ => false,
    }
}

/// Whether trimming or prefix/suffix removal on `of` yields a borrowed slice.
fn is_borrowable_slice(value: &Expr, of: &Expr) -> bool {
    let ExprKind::Method { method, .. } = &value.kind else {
        return false;
    };
    of.ty == Type::Str
        || of.ty == Type::Bytes
            && (matches!(method, Method::Strip | Method::Lstrip | Method::Rstrip)
                || matches!(of.kind, ExprKind::Bytes(_) | ExprKind::Local(_)))
}

/// Whether everything that `value` looks at stays as it is, for as long as the function runs.
pub fn all_stay(value: &Expr, uses: &Uses, copies: &Copies, views: &Views) -> bool {
    let stays = |root: &VarId| {
        let one = &copies.vars[*root];
        let is_given =
            matches!(one.role, Role::Me(Mode::Read) | Role::Param(Mode::Read) | Role::Item);
        let is_once = uses.assigned.get(root).is_none_or(|count| *count == 1);
        let is_free = !views.all.contains(root) && !copies.found.contains(root);
        !one.changes
            && is_once
            && (is_given || views.looks.contains(root) || views.parts.contains(root) || is_free)
    };
    lent_roots(value).is_some_and(|roots| roots.iter().all(stays))
}

/// The variables that a value looks at, or nothing, if it looks at something that has no name.
pub fn lent_roots(value: &Expr) -> Option<Vec<VarId>> {
    if let Some(root) = value.root() {
        return Some(vec![root]);
    }

    match &value.kind {
        ExprKind::Text(_)
        | ExprKind::Bytes(_)
        | ExprKind::Nothing
        | ExprKind::Const(_)
        | ExprKind::ClassConst { .. } => Some(Vec::new()),
        ExprKind::Some(of) | ExprKind::Known(of) | ExprKind::Handled { call: of, .. } => {
            lent_roots(of)
        }

        ExprKind::Choice { yes, no, .. } if value.ty == Type::Str => both_roots(yes, no),
        ExprKind::Method { method: Method::SetDefault, .. } => None,
        ExprKind::Method { method: Method::Get, of, args } if matches!(of.ty, Type::Dict(..)) => {
            get_roots(value, of, args)
        }
        ExprKind::Method { .. } if is_borrowed_expr(value) => {
            let ExprKind::Method { of, .. } = &value.kind else { unreachable!() };
            lent_roots(of)
        }

        _ => match value.lends() {
            Some((_, sources)) => {
                let roots: Option<Vec<Vec<VarId>>> = sources.into_iter().map(lent_roots).collect();
                roots.map(|roots| roots.concat())
            }
            None => lent_roots(value.part_of()?),
        },
    }
}

/// Roots borrowed by `of.get(key)` or `of.get(key, default)`.
fn get_roots(value: &Expr, of: &Expr, args: &[Expr]) -> Option<Vec<VarId>> {
    if args.len() == 1 {
        return lent_roots(of);
    }
    if matches!(value.ty, Type::Maybe(_) | Type::Any(..)) {
        return None;
    }

    let default = &args[1];
    let is_empty_list = matches!(default.ty, Type::List(_))
        && matches!(&default.kind, ExprKind::List(items) if items.is_empty());
    if is_empty_list {
        return lent_roots(of);
    }
    both_roots(of, default)
}

/// Combines borrowed roots of two expressions, returning `None` if either is temporary.
fn both_roots(left: &Expr, right: &Expr) -> Option<Vec<VarId>> {
    let mut roots = lent_roots(left)?;
    roots.extend(lent_roots(right)?);
    Some(roots)
}
