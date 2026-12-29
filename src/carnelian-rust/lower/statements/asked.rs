//! Names that are asked for `None`, and hold the value itself in Rust from there on:
//! `if let Some(age) = age { ... }`, and `let Some(age) = age else { ... };`.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::program::{self, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// `if condition { body }`, where the condition says that a variable is not `None`. The body then
    /// has a variable of the same name for the value. Nothing when Rust cannot say it that way.
    pub fn if_some(
        &mut self,
        condition: &program::Expr,
        body: &[program::Stmt],
    ) -> Option<(Expr, Vec<Stmt>)> {
        let var = is_there(condition)?;
        if !self.holds_value(var, body) {
            return None;
        }

        let (name, value) = self.begin(var, condition)?;
        let body = self.block(body);
        self.asked.remove(&var);
        Some((Expr::IsSome { name, value: Box::new(value) }, body))
    }

    /// The same for `yes if condition else no`.
    pub fn yes_if_some(
        &mut self,
        condition: &program::Expr,
        yes: &program::Expr,
    ) -> Option<(Expr, Expr)> {
        let var = is_there(condition)?;
        let mut found = Found::default();
        found.value(yes, var);
        if !found.is_value() || yes.changed_vars().contains(&var) {
            return None;
        }

        let (name, value) = self.begin(var, condition)?;
        let yes = self.owned(yes);
        self.asked.remove(&var);
        Some((Expr::IsSome { name, value: Box::new(value) }, yes))
    }

    /// `if name is None:` with a block that leaves, before the lines `rest`. These then have a
    /// variable of the same name for the value, up to the end of their block. Gives it too.
    pub fn some_or_leave(
        &mut self,
        line: &program::Stmt,
        rest: &[program::Stmt],
    ) -> Option<(StmtKind, VarId)> {
        let program::StmtKind::If { condition, body, otherwise } = &line.kind else {
            return None;
        };
        let ExprKind::IsNone { of, is_not: false } = &condition.kind else {
            return None;
        };
        let ExprKind::Local(var) = of.kind else {
            return None;
        };

        let leaves = body.iter().any(program::Stmt::ends_block) && otherwise.is_empty();
        if !leaves || !self.holds_value(var, rest) {
            return None;
        }

        let otherwise = self.block(body);
        let (name, value) = self.begin(var, condition)?;
        Some((StmtKind::LetSome { name, value, otherwise }, var))
    }

    /// Lets the name of a variable mean the value in it. Gives the name, and where the value is.
    fn begin(&mut self, var: VarId, condition: &program::Expr) -> Option<(String, Expr)> {
        let (ExprKind::IsNone { of, .. } | ExprKind::Truth(of)) = &condition.kind else {
            return None;
        };

        let (value, rep) = self.inside(of, of.ty.bare());
        self.asked.insert(var, rep);
        Some((self.plan.rust(var), value))
    }

    /// Whether lines look at a variable only as a value that is not `None`, and never change it.
    fn holds_value(&self, var: VarId, lines: &[program::Stmt]) -> bool {
        let mut found = Found::default();
        found.lines(lines, var);
        let changed = self.changed_in(lines);
        found.is_value() && !changed.iter().any(|place| place.root() == Some(var))
    }
}

/// The variable that a condition asks for `None`, when it holds for every other value.
fn is_there(condition: &program::Expr) -> Option<VarId> {
    let of = match &condition.kind {
        ExprKind::IsNone { of, is_not: true } => of,
        ExprKind::Truth(of) if matches!(of.ty.bare(), Type::Class(..) | Type::Rust(_)) => of,
        _ => return None,
    };

    match of.kind {
        ExprKind::Local(var) if matches!(of.ty, Type::Maybe(_)) => Some(var),
        _ => None,
    }
}

/// How a variable is looked at.
#[derive(Default)]
struct Found {
    /// As a value that is not `None`.
    known: bool,
    /// As one that may be.
    whole: bool,
}

impl Found {
    /// Whether it is only the value that is looked at.
    fn is_value(&self) -> bool {
        self.known && !self.whole
    }

    /// Looks through lines, and the blocks in them.
    fn lines(&mut self, lines: &[program::Stmt], var: VarId) {
        for line in lines {
            line.values().into_iter().for_each(|value| self.value(value, var));
            line.blocks().into_iter().for_each(|block| self.lines(block, var));
        }
    }

    /// Looks through a value.
    fn value(&mut self, value: &program::Expr, var: VarId) {
        let is_it = |one: &program::Expr| matches!(one.kind, ExprKind::Local(one) if one == var);

        match &value.kind {
            ExprKind::Known(inner) if is_it(inner) => self.known = true,
            _ if is_it(value) => self.whole = true,
            _ => value.children().into_iter().for_each(|child| self.value(child, var)),
        }
    }
}
