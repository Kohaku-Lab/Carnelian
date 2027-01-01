//! Proven permutations of two items of a single list.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, StmtKind};
use crate::syntax::tree::{self, ExprKind as Written};
use crate::types::Type;

/// Two subscripts, keeping both receivers until their bindings are resolved.
fn indices(pair: &tree::Expr) -> Option<[(&tree::Expr, &tree::Expr); 2]> {
    let Written::Tuple(parts) = &pair.kind else { return None };
    let [first, second] = parts.as_slice() else { return None };
    let Written::Index { of, at } = &first.kind else { return None };
    let Written::Index { of: other, at: next } = &second.kind else { return None };
    Some([(of, at), (other, next)])
}

impl Checker {
    /// A swap is one write only when the two reads are of the two destinations in reverse.
    pub(super) fn swapped(
        &mut self,
        target: &tree::Expr,
        value: &tree::Expr,
    ) -> Option<Vec<StmtKind>> {
        let [(of, a), (other, b)] = indices(target)?;
        let [(source, x), (last, y)] = indices(value)?;
        let place = self.written_place(of)?;
        for one in [other, source, last] {
            if self.written_place(one)? != place {
                return None;
            }
        }

        let list = self.value(of);
        let Type::List(item) = &list.ty else { return None };
        if !list.ty.has_own_parts()
            && [a, b, x, y].iter().any(|e| !matches!(e.kind, Written::Name(_) | Written::Int(_)))
        {
            return None;
        }

        let [right, left, first, second] = [x, y, a, b].map(|e| self.place(e));
        if !self.same_number(&left, &first) || !self.same_number(&right, &second) {
            if !list.ty.has_own_parts() {
                return None;
            }
            let why = "assigning owned items is not supported yet unless the indices prove a swap";
            self.wrong(Kind::Type, target.span, why);
            return Some(vec![]);
        }

        self.change(&list, of.span);
        let effect = [&right, &left, &first, &second].iter().any(|e| e.may_act_or_stop());
        let source = self.own_source.text.get(target.span.start..value.span.end);
        if !effect && source.is_some_and(|s| !s.contains('\n')) {
            // The bounds checks still belong to the right-hand side, in its order.
            return Some(vec![StmtKind::Swap { of: list, first: right, second: left }]);
        }

        let mut lines = Vec::new();
        for at in [right, left] {
            let span = at.span;
            let kind = ExprKind::Index { of: Box::new(list.clone()), at: Box::new(at) };
            lines.push(StmtKind::Value(Expr { kind, ty: item.held().clone(), span }));
        }
        lines.push(StmtKind::Swap { of: list, first, second });
        Some(lines)
    }

    /// A scalar argument returned unchanged, with no access to the list through any input.
    fn projected<'a>(&self, expr: &'a Expr) -> &'a Expr {
        let ExprKind::Call { function, args, .. } = &expr.kind else { return expr };
        let Some(at) = self.projections_of_inputs.get(function) else { return expr };

        if args.iter().any(|one| {
            !matches!(
                one.kind,
                ExprKind::Local(_)
                    | ExprKind::Int(_)
                    | ExprKind::Text(_)
                    | ExprKind::Float(_)
                    | ExprKind::Bool(_)
            ) || !(one.ty.is_plain() || one.ty == Type::Str)
        }) {
            return expr;
        }

        args.get(*at).unwrap_or(expr)
    }

    /// A local or non-lazy constant, with the identity of its declaration.
    pub(crate) fn index_binding(&self, name: &str) -> Option<Expr> {
        if let Some(binding) = self.meaning(name) {
            return Some(binding.place.clone());
        }
        let one = self.consts.get(&self.full(name))?;
        let named = one.reference();
        if named.lazy || one.value.ty != Type::Int {
            return None;
        }
        Some(Expr { kind: ExprKind::Const(named), ty: Type::Int, span: one.value.span })
    }

    /// Equality of resolved index values, not equality of spelling or of evaluation effects.
    pub(crate) fn same_number(&self, one: &Expr, other: &Expr) -> bool {
        match (&self.projected(one).kind, &self.projected(other).kind) {
            (ExprKind::Int(a), ExprKind::Int(b)) => a == b,
            (ExprKind::Local(a), ExprKind::Local(b)) => a == b,
            (ExprKind::Const(a), ExprKind::Const(b)) => !a.lazy && !b.lazy && a.name == b.name,
            (ExprKind::Negate(a), ExprKind::Negate(b)) => self.same_number(a, b),
            (
                ExprKind::Arithmetic { op, left, right },
                ExprKind::Arithmetic { op: other, left: a, right: b },
            ) => op == other && self.same_number(left, a) && self.same_number(right, b),
            _ => false,
        }
    }
}
