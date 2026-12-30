//! Variables and field chains asked for `None`, bound to a Rust local from there on:
//! `if let Some(head) = self.head.as_ref() { ... }`, and `let Some(head) = ... else { ... };`.

mod scan;

use std::collections::HashSet;

use crate::lower::declarations::{asked_place, AskedPlace, Lowerer};
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::plan::lent_roots;
use crate::lower::values::{or_other, text, Rep};
use crate::program::{self, ExprKind};
use crate::types::Type;

use scan::{are_there, Found};

/// Previous `asked` map entry saved before entering a narrowed scope.
pub type SavedAsked = (AskedPlace, Option<(String, Rep)>);

/// How an `if let` / `let ... else` binding holds the narrowed value.
#[derive(Clone, Copy, PartialEq, Eq)]
enum BindMode {
    Read,
    Mut,
}

impl Lowerer<'_> {
    /// `if condition { body }`, where the condition asks that variables or fields are not `None`.
    pub fn if_some(
        &mut self,
        condition: &program::Expr,
        body: &[program::Stmt],
    ) -> Option<(Expr, Vec<Stmt>)> {
        self.bind_branch(&are_there(condition)?, body)
    }

    /// Flips `if place is None: body else: otherwise` to `if let Some(p) = ... { otherwise } else { body }`.
    pub fn if_none_else(
        &mut self,
        condition: &program::Expr,
        otherwise: &[program::Stmt],
    ) -> Option<(Expr, Vec<Stmt>)> {
        let ExprKind::IsNone { of, is_not: false } = &condition.kind else { return None };
        let place = asked_place(of).filter(|_| matches!(of.ty, Type::Maybe(_)))?;
        self.bind_branch(&[(place, condition)], otherwise)
    }

    /// Binds `asked` places for `body`, lowering `body` and restoring prior `asked` entries.
    fn bind_branch(
        &mut self,
        asked: &[(AskedPlace, &program::Expr)],
        body: &[program::Stmt],
    ) -> Option<(Expr, Vec<Stmt>)> {
        let (used, modes) = self.plan_binds(asked, body)?;
        let (condition, saved) = self.begin_all(asked, &used, &modes)?;

        let body = self.block(body);
        self.restore_asked(saved);
        Some((condition, body))
    }

    /// `yes if condition else no`, borrowing `&str` when both branches stay alive and caller only reads.
    pub fn choose(
        &mut self,
        condition: &program::Expr,
        yes: &program::Expr,
        no: &program::Expr,
        ty: &Type,
        owned: bool,
    ) -> (Expr, Rep) {
        let borrow =
            !owned && *ty == Type::Str && lent_roots(yes).is_some() && lent_roots(no).is_some();
        let (condition, made) = match self.yes_if_some(condition, yes, borrow) {
            Some(asked) => asked,
            None if borrow => (self.plain(condition), text(self.value(yes))),
            None => (self.plain(condition), self.owned(yes)),
        };

        let (is_yes_safe, is_no_safe) = (!yes.may_act_or_stop(), !no.may_act_or_stop());
        let no = if borrow { text(self.value(no)) } else { self.owned(no) };
        let rep = if borrow { Rep::Slice } else { Rep::New };
        let is_direct = borrow || ty.is_plain();
        if let Some(made) = or_other(&condition, (&made, is_yes_safe), (&no, is_no_safe), is_direct)
        {
            return (made, rep);
        }

        let expr =
            Expr::Choose { condition: Box::new(condition), yes: Box::new(made), no: Box::new(no) };
        (expr, rep)
    }

    /// The same for `yes if condition else no`, narrowing `None` checks in `condition`.
    fn yes_if_some(
        &mut self,
        condition: &program::Expr,
        yes: &program::Expr,
        borrow: bool,
    ) -> Option<(Expr, Expr)> {
        let asked = are_there(condition)?;
        let changed = yes.changed_vars();
        let mut used = HashSet::new();

        for (place, _) in &asked {
            let mut found = Found::default();
            found.value(yes, place);
            if found.whole || changed.contains(&place.var) {
                return None;
            }
            used.extend(found.known.then(|| place.clone()));
        }

        let modes = vec![BindMode::Read; asked.len()];
        let (condition, saved) = self.begin_all(&asked, &used, &modes)?;
        let yes = if borrow { text(self.value(yes)) } else { self.owned(yes) };
        self.restore_asked(saved);
        Some((condition, yes))
    }

    /// `if place is None:` with a block that leaves, before `rest`: emits `let Some(p) = ... else { ... };`.
    pub fn some_or_leave(
        &mut self,
        line: &program::Stmt,
        rest: &[program::Stmt],
    ) -> Option<(StmtKind, SavedAsked)> {
        let program::StmtKind::If { condition, body, otherwise } = &line.kind else { return None };
        let ExprKind::IsNone { of, is_not: false } = &condition.kind else { return None };
        let place = asked_place(of).filter(|_| matches!(of.ty, Type::Maybe(_)))?;

        if !otherwise.is_empty() || !body.iter().any(program::Stmt::ends_block) {
            return None;
        }
        let mode = self.bind_mode(&place, rest)?;

        let otherwise = self.block(body);
        let (name, value, saved) = self.begin(&place, condition, mode)?;
        Some((StmtKind::LetSome { name, value, otherwise }, saved))
    }

    /// Restores previous `asked` entries after leaving a narrowed scope.
    pub fn restore_asked(&mut self, saved: Vec<SavedAsked>) {
        for (place, prev) in saved.into_iter().rev() {
            match prev {
                Some(old) => drop(self.asked.insert(place, old)),
                None => drop(self.asked.remove(&place)),
            }
        }
    }

    /// Checks whether every asked place in `asked` can be bound for `body` and picks read vs mut mode.
    fn plan_binds(
        &self,
        asked: &[(AskedPlace, &program::Expr)],
        body: &[program::Stmt],
    ) -> Option<(HashSet<AskedPlace>, Vec<BindMode>)> {
        let (mut used, mut modes) = (HashSet::new(), Vec::with_capacity(asked.len()));

        for (place, _) in asked {
            let found = Found::in_lines(body, place);
            if found.whole {
                return None;
            }

            let mode = match found.known {
                true => {
                    used.insert(place.clone());
                    self.bind_mode(place, body)?
                }
                false => BindMode::Read,
            };
            modes.push(mode);
        }

        Some((used, modes))
    }

    /// Binds all asked places when at least one is used as a narrowed value.
    fn begin_all(
        &mut self,
        asked: &[(AskedPlace, &program::Expr)],
        used: &HashSet<AskedPlace>,
        modes: &[BindMode],
    ) -> Option<(Expr, Vec<SavedAsked>)> {
        if used.is_empty() {
            return None;
        }

        let (mut names, mut values, mut saved) = (Vec::new(), Vec::new(), Vec::new());
        for ((place, condition), mode) in asked.iter().zip(modes) {
            let Some((name, value, prev)) = self.begin(place, condition, *mode) else {
                self.restore_asked(saved);
                return None;
            };
            names.push(name);
            values.push(value);
            saved.push(prev);
        }

        if names.len() == 1 {
            let (name, value) = (names.remove(0), values.remove(0));
            return Some((Expr::IsSome { name, value: Box::new(value) }, saved));
        }

        let parts: Vec<String> = names
            .iter()
            .zip(asked)
            .map(|(n, (p, _))| match used.contains(p) {
                true => format!("Some({n})"),
                false => "Some(_)".to_owned(),
            })
            .collect();

        let pattern = format!("({})", parts.join(", "));
        Some((Expr::IsLet { pattern, value: Box::new(Expr::Tuple(values)) }, saved))
    }

    /// Binds one asked place to a Rust local, returning `(rust_name, option_expr, saved_entry)`.
    fn begin(
        &mut self,
        place: &AskedPlace,
        condition: &program::Expr,
        mode: BindMode,
    ) -> Option<(String, Expr, SavedAsked)> {
        let (ExprKind::IsNone { of, .. } | ExprKind::Truth(of)) = &condition.kind else {
            return None;
        };

        let (value, rep) = match mode {
            BindMode::Read => self.inside(of, of.ty.bare()),
            BindMode::Mut => {
                let method = if self.is_boxed_field(of) { "as_deref_mut" } else { "as_mut" };
                (self.place(of).expr.method(method, vec![]), Rep::MutRef)
            }
        };

        let rust_name = match place.fields.last() {
            Some(field) => self.plan.fresh(field),
            None => self.plan.rust(place.var),
        };
        let prev = self.asked.insert(place.clone(), (rust_name.clone(), rep));
        Some((rust_name, value, (place.clone(), prev)))
    }

    /// Determines whether `place` can be bound across `lines`, and whether it needs `as_mut()`.
    fn bind_mode(&self, place: &AskedPlace, lines: &[program::Stmt]) -> Option<BindMode> {
        let found = Found::in_lines(lines, place);
        if !found.is_value() {
            return None;
        }

        let mut mutated_inside = false;
        for target in &self.changed_in(lines) {
            let Some(tp) = asked_place(target) else {
                if target.root() == Some(place.var) {
                    return None;
                }
                continue;
            };

            if tp.var != place.var {
                continue;
            }
            let inner_mut = tp == *place && matches!(target.kind, ExprKind::Known(_));
            if !inner_mut && place.fields.starts_with(&tp.fields) {
                return None;
            }
            mutated_inside |= inner_mut || tp.fields.starts_with(&place.fields);
        }

        match mutated_inside {
            false => Some(BindMode::Read),
            true if !place.fields.is_empty() && !found.ancestor_whole => Some(BindMode::Mut),
            true => None,
        }
    }
}
