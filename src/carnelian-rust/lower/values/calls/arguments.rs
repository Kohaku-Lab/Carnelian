//! Arguments of a call that changes some of them.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::values::look_inside;
use crate::program::{self, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// The arguments of a call. `changed` is what a method is called on and changes. Rust lends
    /// something to nobody else while it is changed, so what looks at it has to be worked out on
    /// the lines before.
    pub fn arguments(
        &mut self,
        changed: Option<&program::Expr>,
        args: &[program::Expr],
    ) -> (Vec<Stmt>, Vec<Expr>) {
        let before = needed_before(changed, args);
        let mut lines = Vec::new();

        let args = args.iter().zip(before).map(|(arg, is_before)| {
            if !is_before {
                return match &arg.kind {
                    ExprKind::Give(_) => self.plain(arg),
                    ExprKind::List(_) => self.read(arg).as_slice(),
                    _ => self.read(arg),
                };
            }

            let name = self.plan.fresh("arg");
            let value = Some(self.owned(arg));
            let kind = StmtKind::Let { mutable: false, name: name.clone(), ty: None, value };
            lines.push(Stmt { kind, span: arg.span });

            let is_given = arg.ty.is_plain() || matches!(arg.kind, ExprKind::Give(_));
            let name = Expr::Name(name);
            match &arg.ty {
                _ if is_given => name,
                Type::Maybe(inner) => look_inside(name, inner),
                _ => name.borrow(),
            }
        });
        let args = args.collect();
        (lines, args)
    }
}

impl Lowerer<'_> {
    /// What a method that changes `of` is given, with the lines that work it out before. That is
    /// needed where `args`, as the program writes it, looks at the same variable, unless Rust
    /// `can_wait` with the change until it has all of it.
    pub fn before(
        &mut self,
        of: &program::Expr,
        args: &[&program::Expr],
        given: Vec<Expr>,
        can_wait: bool,
    ) -> (Vec<Stmt>, Vec<Expr>) {
        let is_seen = |root: VarId| args.iter().any(|arg| arg.vars().contains(&root));
        let is_changed = |root: VarId| args.iter().any(|arg| arg.changed_vars().contains(&root));
        let can_wait = can_wait && !of.root().is_some_and(is_changed);
        if can_wait || !of.root().is_some_and(is_seen) {
            return (vec![], given);
        }

        let mut lines = Vec::new();
        let given = given.into_iter().map(|one| {
            if matches!(
                one,
                Expr::Name(_) | Expr::Line(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_)
            ) {
                return one;
            }

            let name = self.plan.fresh("arg");
            let kind =
                StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(one) };
            lines.push(Stmt { kind, span: of.span });
            Expr::Name(name)
        });
        let given = given.collect();
        (lines, given)
    }
}

/// Which arguments have to be worked out before the call.
fn needed_before(changed: Option<&program::Expr>, args: &[program::Expr]) -> Vec<bool> {
    let is_lent = |arg: &program::Expr| matches!(arg.kind, ExprKind::Lend(_));
    let roots = |arg: &program::Expr| -> HashSet<VarId> { arg.changed_vars() };

    // Whether an argument looks at something that another part of the call changes.
    let looks = |at: usize, arg: &program::Expr| {
        let vars = arg.vars();
        let others = args.iter().enumerate().filter(|(other, _)| *other != at);
        let by_others = others.into_iter().any(|(_, other)| !vars.is_disjoint(&roots(other)));

        let by_method = changed.is_some_and(|of| {
            let is_seen = of.root().is_some_and(|root| vars.contains(&root));
            is_seen && (!arg.ty.is_plain() || !of.is_direct())
        });
        by_others || by_method
    };

    let needed: Vec<bool> =
        args.iter().enumerate().map(|(at, arg)| !is_lent(arg) && looks(at, arg)).collect();
    if !needed.contains(&true) {
        return needed;
    }

    // What does something stays in its order.
    let needed = needed.into_iter().zip(args);
    needed.map(|(is_needed, arg)| is_needed || !is_lent(arg) && arg.does_something()).collect()
}
