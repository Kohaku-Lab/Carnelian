//! What somebody else keeps, so that a function may lend it.

mod gathered;
mod lent;

use std::collections::{HashMap, HashSet};

use crate::program::{Expr, ExprKind, Mode, Role, Stmt, StmtKind, VarId, Variable};
use crate::source::Span;
use crate::types::builtins::Method;

pub use lent::{Keeps, Lent};

/// What is known about the names of a function, and what it returns.
pub struct Kept<'a> {
    vars: &'a [Variable],
    pub returned: Vec<&'a Expr>,
    /// The values of each name, in their order.
    values: HashMap<VarId, Vec<&'a Expr>>,
    /// Those that change where they are.
    changed: HashSet<VarId>,
    /// The names of the function that never mean anything but what somebody else keeps.
    pub names: HashSet<VarId>,
    /// The new lists that only hold what somebody else keeps.
    pub gathered: HashSet<VarId>,
}

impl<'a> Kept<'a> {
    /// Goes through the lines of a function.
    pub fn new(vars: &'a [Variable], body: &'a [Stmt]) -> Self {
        let mut kept = Self {
            vars,
            returned: Vec::new(),
            values: HashMap::new(),
            changed: HashSet::new(),
            names: HashSet::new(),
            gathered: HashSet::new(),
        };
        kept.block(body);
        kept.find_names();
        kept.gather(body);
        kept
    }

    /// Goes through these lines and the blocks below them.
    fn block(&mut self, lines: &'a [Stmt]) {
        for line in lines {
            match &line.kind {
                StmtKind::Return(value) => self.returned.extend(value),

                StmtKind::Set { var, value, .. } => {
                    self.values.entry(*var).or_default().push(value);
                }
                StmtKind::Put { place, .. } | StmtKind::Delete(place) => {
                    self.changed.extend(place.root());
                }
                StmtKind::Swap { of, .. } => self.changed.extend(of.root()),
                _ => {}
            }

            let changed = line.values().into_iter().flat_map(Expr::changed_vars);
            self.changed.extend(changed);
            line.blocks().into_iter().for_each(|block| self.block(block));
        }
    }

    /// Finds the names that only mean what is kept. One may stand for another, so each counts until something else is
    /// found in it.
    fn find_names(&mut self) {
        let is_open = |var: &VarId| {
            let one = &self.vars[*var];
            let borrows = one.ty.foreign().is_some_and(|foreign| foreign.borrows);
            let is_ours = one.role == Role::Local && !one.ty.is_plain() && !borrows;

            let has_value = |value: &&Expr| !matches!(value.kind, ExprKind::Nothing);
            is_ours && !self.changed.contains(var) && self.values[var].iter().any(has_value)
        };
        self.names = self.values.keys().copied().filter(is_open).collect();

        loop {
            let is_made =
                |var: &VarId| self.values[var].iter().any(|value| self.not_lent(value).is_some());
            let lost: Vec<VarId> = self.names.iter().copied().filter(is_made).collect();
            if lost.is_empty() {
                return;
            }
            lost.iter().for_each(|var| {
                self.names.remove(var);
            });
        }
    }

    /// Whether something else keeps the items of `of`: a place that stays, or what a new list only looks at.
    fn is_kept(&self, of: &Expr) -> bool {
        match (&of.kind, of.lends()) {
            (ExprKind::Local(var), _) if self.gathered.contains(var) => true,
            (_, Some((lent, sources))) if lent.is_list => {
                sources.into_iter().all(|one| self.not_lent(one).is_none())
            }
            _ => self.not_lent(of).is_none(),
        }
    }

    /// Whether a name means something that stays there after the function.
    fn is_name_of_kept(&self, var: VarId) -> bool {
        let one = &self.vars[var];

        match one.role {
            Role::Me(Mode::Read) | Role::Param(Mode::Read) => true,
            Role::Item => one.from.as_ref().is_some_and(|of| self.is_kept(of)),
            Role::Local => self.names.contains(&var),
            _ => false,
        }
    }

    /// The part of a list for `list[view T]` that nobody keeps, and whether it is one with a name.
    pub fn not_items(&self, value: &Expr) -> Option<(Span, bool)> {
        match &value.kind {
            ExprKind::Comprehension(made) => self.not_lent(&made.element),
            ExprKind::List(items) => items.iter().find_map(|one| self.not_lent(one)),
            ExprKind::Choice { yes: one, no: other, .. }
            | ExprKind::Join { left: one, right: other } => {
                self.not_items(one).or_else(|| self.not_items(other))
            }

            ExprKind::Handled { call, .. } => self.not_items(call),
            ExprKind::Local(var) if self.gathered.contains(var) => None,

            _ => match value.lends() {
                Some((lent, sources)) if lent.is_list => {
                    sources.into_iter().find_map(|one| self.not_lent(one))
                }
                _ => self.not_lent(value),
            },
        }
    }

    /// The same for one value.
    pub fn not_lent(&self, value: &Expr) -> Option<(Span, bool)> {
        match &value.kind {
            ExprKind::Nothing | ExprKind::Text(_) | ExprKind::Bytes(_) | ExprKind::Broken => None,
            ExprKind::Local(var) => (!self.is_name_of_kept(*var)).then_some((value.span, true)),

            ExprKind::Some(inner) | ExprKind::Known(inner) => self.not_lent(inner),
            ExprKind::Choice { yes, no, .. } => self.not_lent(yes).or_else(|| self.not_lent(no)),

            ExprKind::Handled { call, .. } => self.not_lent(call),
            ExprKind::Method { method: Method::Get, of, args } if args.len() == 1 => {
                self.not_lent(of)
            }
            ExprKind::Field { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Slice { of, step: None, .. } => self.not_lent(of),

            _ => match value.lends() {
                Some((lent, sources)) if !lent.is_list => {
                    sources.into_iter().find_map(|one| self.not_lent(one))
                }
                _ => Some((value.span, false)),
            },
        }
    }
}
