//! What a function returns as a `view`, which somebody else has to keep.

use std::collections::{HashMap, HashSet};

use crate::check::checker::{Checker, View};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Mode, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::types::builtins::Method;

impl Checker {
    /// Checks that what a function returns as a `view` is a part of what it was given. That is known at its end, when
    /// it is clear which names never change.
    pub fn lends_out(&mut self, body: &[Stmt]) {
        if self.view == View::None {
            return;
        }
        let mut names = Names::default();
        names.block(body);

        for value in names.returned.clone() {
            self.lends_one(value, &names);
        }
    }

    /// The same for one value that is returned.
    fn lends_one(&mut self, value: &Expr, names: &Names) {
        let wrong = match self.view {
            View::None => None,
            View::Whole { .. } => self.not_lent(value, names),
            View::Items { .. } => self.not_items(value, names),
        };
        let Some((span, is_named)) = wrong else {
            return;
        };

        let message = match is_named {
            true => "this belongs to the function, and is gone when it ends",
            false => "this is made here, so nobody keeps it for a `view`",
        };
        let wrong = Diagnostic::new(Kind::Type, span, message);

        let wrong = match self.view {
            View::Items { .. } if is_named => {
                wrong.or("make the list where it is given", "return [one for one in ... if ...]")
            }
            _ => wrong,
        };
        let write = format!("-> {}", self.gives);
        self.found.push(wrong.or("give a value of its own", write));
    }

    /// Whether something else keeps the items of `of`: a place that stays, or what a new list only looks at.
    fn is_kept(&self, of: &Expr, names: &Names) -> bool {
        match of.lends() {
            Some((lent, sources)) if lent.is_list => {
                sources.into_iter().all(|one| self.not_lent(one, names).is_none())
            }
            _ => self.not_lent(of, names).is_none(),
        }
    }

    /// Whether a name means something that stays there after the function.
    fn is_name_of_kept(&self, var: VarId, names: &Names) -> bool {
        let one = &self.vars[var];

        match (&one.role, names.first.get(&var)) {
            (Role::Me(Mode::Read) | Role::Param(Mode::Read), _) => true,
            (Role::Item, _) => one.from.as_ref().is_some_and(|of| self.is_kept(of, names)),
            (Role::Local, Some(value)) => {
                let is_steady = !one.changes && !names.renewed.contains(&var);
                is_steady && one_lent(value) && self.not_lent(value, names).is_none()
            }
            _ => false,
        }
    }

    /// The part of a list for `list[view T]` that nobody keeps, and whether it is one with a name.
    fn not_items(&self, value: &Expr, names: &Names) -> Option<(Span, bool)> {
        match &value.kind {
            ExprKind::Comprehension(made) => self.not_lent(&made.element, names),
            ExprKind::List(items) => items.iter().find_map(|one| self.not_lent(one, names)),
            ExprKind::Choice { yes, no, .. } => {
                self.not_items(yes, names).or_else(|| self.not_items(no, names))
            }

            ExprKind::Handled { call, .. } => self.not_items(call, names),
            ExprKind::Broken => None,

            _ => match value.lends() {
                Some((lent, sources)) if lent.is_list => {
                    sources.into_iter().find_map(|one| self.not_lent(one, names))
                }
                _ => Some((value.span, matches!(value.kind, ExprKind::Local(_)))),
            },
        }
    }

    /// The same for one value.
    fn not_lent(&self, value: &Expr, names: &Names) -> Option<(Span, bool)> {
        match &value.kind {
            ExprKind::Nothing | ExprKind::Text(_) | ExprKind::Bytes(_) | ExprKind::Broken => None,
            ExprKind::Local(var) => {
                (!self.is_name_of_kept(*var, names)).then_some((value.span, true))
            }

            ExprKind::Some(inner) | ExprKind::Known(inner) => self.not_lent(inner, names),
            ExprKind::Choice { yes, no, .. } => {
                self.not_lent(yes, names).or_else(|| self.not_lent(no, names))
            }

            ExprKind::Handled { call, .. } => self.not_lent(call, names),
            ExprKind::Method { method: Method::Get, of, args } if args.len() == 1 => {
                self.not_lent(of, names)
            }
            ExprKind::Field { of, .. }
            | ExprKind::Part { of, .. }
            | ExprKind::Index { of, .. }
            | ExprKind::Entry { of, .. }
            | ExprKind::Slice { of, .. } => self.not_lent(of, names),

            _ => match value.lends() {
                Some((lent, sources)) if !lent.is_list => {
                    sources.into_iter().find_map(|one| self.not_lent(one, names))
                }
                _ => Some((value.span, false)),
            },
        }
    }
}

/// Whether a value is one that a function lends, and no list of such.
fn one_lent(value: &Expr) -> bool {
    let call = match &value.kind {
        ExprKind::Handled { call, .. } => call,
        _ => value,
    };
    call.lends().is_some_and(|(lent, _)| !lent.is_list)
}

/// The names of a function that get a value, and what it returns.
#[derive(Default)]
struct Names<'a> {
    returned: Vec<&'a Expr>,
    /// The first value of each name.
    first: HashMap<VarId, &'a Expr>,
    /// Those that get another one.
    renewed: HashSet<VarId>,
}

impl<'a> Names<'a> {
    /// Goes through these lines and the blocks below them.
    fn block(&mut self, lines: &'a [Stmt]) {
        for line in lines {
            match &line.kind {
                StmtKind::Return(value) => self.returned.extend(value),

                StmtKind::Set { var, value, is_first: true } => {
                    if self.first.insert(*var, value).is_some() {
                        self.renewed.insert(*var);
                    }
                }
                StmtKind::Set { var, .. } => {
                    self.renewed.insert(*var);
                }
                _ => {}
            }
            line.blocks().into_iter().for_each(|block| self.block(block));
        }
    }
}
