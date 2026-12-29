//! Which names can be a reference to something that stays where it is.

use crate::lower::plan::uses::Uses;
use crate::lower::plan::views::copies::Copies;
use crate::lower::plan::views::Views;
use crate::program::{Expr, ExprKind, Mode, Role, VarId};

/// Whether a variable can be a reference to what `value` is, which a function lends.
pub fn can_look(value: &Expr, uses: &Uses, copies: &Copies, views: &Views) -> bool {
    let call = match &value.kind {
        ExprKind::Handled { call, .. } => call,
        _ => value,
    };
    let is_one = call.lends().is_some_and(|(lent, _)| !lent.is_list);
    is_one && !value.ty.is_plain() && all_stay(value, uses, copies, views)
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
        ExprKind::Text(_) | ExprKind::Bytes(_) | ExprKind::Nothing => Some(Vec::new()),
        ExprKind::Some(of) | ExprKind::Handled { call: of, .. } => lent_roots(of),

        _ => match value.lends() {
            Some((_, sources)) => {
                let roots: Option<Vec<Vec<VarId>>> = sources.into_iter().map(lent_roots).collect();
                roots.map(|roots| roots.concat())
            }
            None => lent_roots(value.part_of()?),
        },
    }
}
