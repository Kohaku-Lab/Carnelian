//! The value of a `match`, and the lines for each case.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{self, Expr, Sign, Stmt, StmtKind, Why};
use crate::lower::plan::every_value;
use crate::lower::statements::cases::patterns::{By, Pattern};
use crate::lower::statements::in_tuple;
use crate::lower::types::owned;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, Arm, Case, Logic, VarId};
use crate::types::Type;

/// What a `match` compares: one value, or several that stand side by side.
struct Subjects<'a> {
    parts: &'a [program::Expr],
    /// How each of them is given to its patterns.
    by: Vec<By>,
    is_apart: bool,
}

impl Subjects<'_> {
    /// Which of the values a variable of this case has a part of.
    fn place_of(&self, case: &Case, var: VarId) -> usize {
        let count = if self.is_apart { self.parts.len() } else { 0 };
        (0..count).find(|at| has_in_column(case, *at, var)).unwrap_or(0)
    }
}

impl Lowerer<'_> {
    /// `match subject { pattern => { body } }`.
    pub fn matched(&mut self, subject: &program::Expr, arms: &[Arm]) -> Vec<StmtKind> {
        // Values that stand side by side are looked at where they are.
        let (parts, is_apart) = match &subject.kind {
            program::ExprKind::Tuple(parts) => (parts.as_slice(), true),
            _ => (std::slice::from_ref(subject), false),
        };

        let by = parts.iter().enumerate().map(|(at, part)| {
            let changes = |arm: &Arm| {
                let vars = arm.case.vars().into_iter();
                let mut vars = vars.filter(|var| !is_apart || has_in_column(&arm.case, at, *var));
                vars.any(|var| self.plan.changes(var) && !self.is_rest(arms, var))
            };

            match arms.iter().any(changes) {
                true => By::Change,
                false if part.ty.is_plain() => By::Value,
                false => By::Reference,
            }
        });
        let subjects = Subjects { parts, by: by.collect(), is_apart };

        let has_lists = arms.iter().any(|arm| has_list(&arm.case));
        let values = parts.iter().zip(&subjects.by);
        let mut values: Vec<Expr> =
            values.map(|(part, by)| self.compared_value(part, *by, has_lists)).collect();
        let subject = if is_apart { Expr::Tuple(values) } else { values.remove(0) };

        let mut lines = Vec::new();
        let arms = arms.iter().flat_map(|arm| self.arms(arm, &subjects, &mut lines)).collect();
        lines.push(StmtKind::Match { takes: None, subject, arms, at: None });
        lines
    }

    /// The value as Rust can compare it with patterns.
    fn compared_value(&mut self, subject: &program::Expr, by: By, has_lists: bool) -> Expr {
        if by == By::Change {
            let place = self.place(subject).expr;

            return match &subject.ty {
                Type::Maybe(inner)
                    if (has_lists && inner.is_slice()) || self.is_boxed_field(subject) =>
                {
                    place.method("as_deref_mut", vec![])
                }
                Type::Maybe(_) => place.method("as_mut", vec![]),
                Type::List(_) => place.method("as_mut_slice", vec![]),
                _ => self.lend(subject),
            };
        }

        match &subject.ty {
            ty if ty.is_plain() => self.plain(subject),
            Type::Maybe(inner) => self.read_maybe(subject, inner),
            ty if ty.is_slice() => self.read_exactly(subject),
            _ => self.read(subject),
        }
    }

    /// The alternatives of one case, with their own tests and a shared source guard.
    fn arms(
        &mut self,
        arm: &Arm,
        subjects: &Subjects,
        lines: &mut Vec<StmtKind>,
    ) -> Vec<forms::Arm> {
        let mut used = HashSet::new();
        every_value(&arm.body, &mut |value| used.extend(value.vars()));
        used.extend(arm.guard.iter().flat_map(program::Expr::vars));

        let mut found = Pattern {
            by: subjects.by[0],
            used: &used,
            tests: Vec::new(),
            boxed: Vec::new(),
            choices: Vec::new(),
            depth: 0,
        };
        let mut tried = None;
        let mut sides = Vec::new();

        loop {
            let pattern = match subjects.is_apart {
                true => self.side_by_side(&arm.case, &subjects.by, &mut found),
                false => self.pattern(&arm.case, &mut found, true),
            };

            if arm.guard.is_some() && !found.choices.is_empty() {
                let name = tried.get_or_insert_with(|| self.guard_flag(lines));
                let args = vec![Expr::BorrowMut(Box::new(Expr::name(name))), Expr::Bool(true)];
                let call = Expr::Call { function: "std::mem::replace".to_owned(), args };
                found.tests.push(Expr::Not(Box::new(call)));
            }
            let guard = arm.guard.as_ref().map(|guard| self.plain(guard));
            let both = |left, right| Expr::binary(left, Sign::Logic(Logic::And), right);
            let guard = found.tests.drain(..).chain(guard).reduce(both);

            let mut body = self.own_names(arm, subjects, &used, &found.boxed);
            body.extend(self.block(&arm.body));
            self.derefs.retain(|var| !arm.case.vars().contains(var));
            sides.push(forms::Arm { pattern, guard, body });
            found.boxed.clear();
            if !found.advance() {
                return sides;
            }
        }
    }

    /// Only the first matching side of a case evaluates its guard.
    fn guard_flag(&mut self, lines: &mut Vec<StmtKind>) -> String {
        let name = self.plan.fresh("tried");
        lines.push(StmtKind::Let {
            mutable: true,
            name: name.clone(),
            ty: None,
            value: Some(Expr::Bool(false)),
        });
        name
    }

    /// The lines that give names of a case something of their own, where what the pattern gives does not do.
    fn own_names(
        &mut self,
        arm: &Arm,
        subjects: &Subjects,
        used: &HashSet<VarId>,
        boxed: &[VarId],
    ) -> Vec<Stmt> {
        // What the lines change is no longer borrowed then, nor what they look at while others change it.
        let mut seen: Vec<program::Expr> = Vec::new();
        every_value(&arm.body, &mut |value| seen.extend(value.places().into_iter().cloned()));
        let changed = self.changed_in(&arm.body);
        let mut lines = Vec::new();

        for var in arm.case.vars().into_iter().filter(|var| used.contains(var)) {
            let at = subjects.place_of(&arm.case, var);
            let (by, span) = (subjects.by[at], self.plan.told.named_at(var));
            if boxed.contains(&var) {
                lines.push(Stmt { kind: self.reached(var, by), span });
            }

            // A new list, or something that is not where it was.
            let is_rest = rests(&arm.case).contains(&var);
            let is_own = is_rest && (by == By::Change || self.plan.changes(var));

            let is_it = |place: &program::Expr| subjects.parts[at].is_touched_by(place);
            let is_disturbed = match by {
                By::Value => false,
                By::Reference => changed.iter().any(is_it),
                By::Change => changed.iter().chain(&seen).any(is_it),
            };

            if is_own || is_disturbed && !self.plan.changes(var) {
                let why = if is_disturbed { Why::Changes } else { Why::Kept };
                let kind = self.copied(var, is_rest, why);
                lines.push(Stmt { kind, span });
            }
        }
        lines
    }

    /// The pattern for values that stand side by side, each of which is given in its own way.
    fn side_by_side(&mut self, case: &Case, by: &[By], found: &mut Pattern) -> String {
        match case {
            Case::Tuple(cases) => {
                let cases = cases.iter().zip(by).map(|(case, by)| {
                    found.by = *by;
                    self.pattern(case, found, true)
                });
                in_tuple(cases.collect())
            }

            Case::Either(all) => {
                let split = all.iter().any(|side| match side {
                    Case::Tuple(parts) => parts.iter().any(|part| part.needs_test(true)),
                    _ => side.needs_test(true),
                });
                self.alternatives(all, found, split, |c, one, f| c.side_by_side(one, by, f))
            }
            _ => "_".to_owned(),
        }
    }

    /// `let name: &ty = name;` for a value that stands on its own, which is reached through what it stands
    /// in.
    fn reached(&self, var: VarId, by: By) -> StmtKind {
        let sign = if by == By::Change { "&mut " } else { "&" };
        let name = self.plan.rust(var);
        let ty = Some(format!("{sign}{}", owned(&self.types[var])));
        let value = Some(Expr::name(&name));
        StmtKind::Let { mutable: false, name, ty, value }
    }

    /// `let name = name.clone();`, for a variable that a pattern gave a reference.
    fn copied(&mut self, var: VarId, is_rest: bool, why: Why) -> StmtKind {
        let (name, ty) = (self.plan.rust(var), self.types[var].clone());
        let made = Expr::name(&name);
        if !self.derefs.contains(&var) && !ty.is_plain() {
            self.note_variable(var, why);
        }
        let value = match self.derefs.remove(&var) {
            true => made.deref(),
            false if is_rest => made.method("to_vec", vec![]),
            false => Lowered::new(made, self.reps[var]).owned(&ty),
        };

        if self.reps[var] != Rep::Plain {
            self.reps[var] = Rep::Place;
        }
        StmtKind::Let { mutable: self.plan.changes(var), name, ty: None, value: Some(value) }
    }

    /// Whether a variable has the items that others leave, which is a list of its own.
    fn is_rest(&self, arms: &[Arm], var: VarId) -> bool {
        arms.iter().any(|arm| rests(&arm.case).contains(&var))
    }
}

/// The variables for what other cases leave of a list.
fn rests(case: &Case) -> Vec<VarId> {
    let own = match case {
        Case::List { rest: Some(Some(var)), .. } => Some(*var),
        _ => None,
    };
    own.into_iter().chain(case.children().into_iter().flat_map(rests)).collect()
}

/// Whether a case looks at the items of a list.
fn has_list(case: &Case) -> bool {
    matches!(case, Case::List { .. }) || case.children().into_iter().any(has_list)
}

/// Whether the case for the value at `at` of several gives this variable.
fn has_in_column(case: &Case, at: usize, var: VarId) -> bool {
    match case {
        Case::Tuple(cases) => cases.get(at).is_some_and(|case| case.vars().contains(&var)),
        Case::Either(all) => all.iter().any(|one| has_in_column(one, at, var)),
        _ => false,
    }
}
