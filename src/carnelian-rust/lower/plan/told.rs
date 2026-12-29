//! What a user is told about the variables of a function: where each is needed, and what runs again and again.

use std::collections::{HashMap, HashSet};

use crate::lower::plan::uses::place;
use crate::program::{Each, Expr, ExprKind, Function, Role, Stmt, StmtKind, VarId, Variable};
use crate::source::Span;
use crate::types::builtins::Method;

/// Where a borrowed local gets its value from, when every assignment shares one origin.
#[derive(Clone, Debug)]
pub enum Origin {
    /// Inside another value (`of`).
    Part(Span),
    /// A slice of a named value (`Some`) or a temporary (`None`).
    Slice(Option<Span>),
    /// A module or class constant.
    Constant,
}

/// Every place where a variable is used, and the values that a loop comes to more than once.
#[derive(Default)]
pub struct Told {
    pub vars: Vec<Variable>,
    /// Where each variable stands, and in which loop that is. A loop has a number, and 0 is outside of all.
    uses: HashMap<VarId, Vec<(Span, usize)>>,
    /// The loop in which each variable got its first value.
    homes: HashMap<VarId, usize>,
    /// Where a variable borrows from, if it is only assigned from one origin.
    origins: HashMap<VarId, Option<Origin>>,
    /// How often each variable is called, outside of functions that are values.
    calls: HashMap<VarId, usize>,
    /// How many of these functions are around the value at hand.
    deep: usize,
    /// The values in loops, by where they are in memory.
    repeated: HashSet<usize>,
    count: usize,
}

impl Told {
    /// Goes through a function.
    pub fn new(function: &Function) -> Self {
        let mut told = Self { vars: function.vars.clone(), ..Self::default() };
        for (var, one) in function.vars.iter().enumerate() {
            if matches!(one.role, Role::Me(_) | Role::Param(_)) {
                told.homes.insert(var, 0);
            }
        }
        told.block(&function.body, 0);
        told
    }

    /// Whether a loop comes to a value again and again.
    pub fn is_repeated(&self, value: &Expr) -> bool {
        self.repeated.contains(&place(value))
    }

    /// Where a variable gets its name.
    pub fn named_at(&self, var: VarId) -> Span {
        let one = self.vars.get(var);
        one.map_or(Span::default(), |one| Span { start: one.site, end: one.site + one.name.len() })
    }

    /// The first place behind `here` where a variable is used.
    pub fn next(&self, var: VarId, here: Span) -> Option<Span> {
        let behind = |(span, _): &(Span, usize)| (span.start >= here.end).then_some(*span);
        self.uses.get(&var)?.iter().filter_map(behind).min_by_key(|span| span.start)
    }

    /// Whether all that is done with a function is to call it.
    pub fn is_only_called(&self, var: VarId) -> bool {
        let calls = self.calls.get(&var).copied().unwrap_or(0);
        calls > 0 && self.uses.get(&var).is_some_and(|uses| uses.len() == calls)
    }

    /// Every other place where it is used.
    pub fn others(&self, var: VarId, here: Span) -> Vec<Span> {
        let uses = self.uses.get(&var).into_iter().flatten();
        uses.map(|(span, _)| *span).filter(|span| *span != here).collect()
    }

    /// Whether the next turn of a loop around `here` uses a variable from outside of it.
    pub fn is_needed_again(&self, var: VarId, here: Span) -> bool {
        let Some(home) = self.homes.get(&var) else {
            return false;
        };
        let uses = self.uses.get(&var).into_iter().flatten();
        uses.filter(|(span, _)| *span == here).any(|(_, inside)| inside != home)
    }

    /// Whether a variable gets its first value again and again.
    pub fn is_of_a_loop(&self, var: VarId) -> bool {
        self.homes.get(&var).is_some_and(|home| *home > 0)
    }

    /// Where a borrowed local gets its value from, when known from a single source.
    pub fn origin(&self, var: VarId) -> Option<&Origin> {
        self.origins.get(&var)?.as_ref()
    }

    /// Records an origin for `var`, clearing it if `var` is assigned more than once.
    fn note_origin(&mut self, var: VarId, origin: Option<Origin>) {
        self.origins.entry(var).and_modify(|slot| *slot = None).or_insert(origin);
    }

    /// Goes through the lines of a block.
    fn block(&mut self, lines: &[Stmt], inside: usize) {
        for line in lines {
            for var in given(line) {
                self.homes.entry(var).or_insert(inside);
            }

            match &line.kind {
                StmtKind::Set { var, value, .. } => self.note_origin(*var, origin_of(value)),
                StmtKind::Unpack { slot, value } => {
                    for var in slot.vars() {
                        self.note_origin(var, Some(Origin::Part(value.span)));
                    }
                }

                StmtKind::Match { subject, arms } => {
                    for var in arms.iter().flat_map(|arm| arm.case.vars()) {
                        self.homes.insert(var, inside);
                        self.note_origin(var, Some(Origin::Part(subject.span)));
                    }
                }
                _ => {}
            }

            // The condition of a `while` belongs to its turns, and what a `for` goes through does not.
            let below = match line.kind {
                StmtKind::While { .. } | StmtKind::For { .. } => self.another(),
                _ => inside,
            };
            if let StmtKind::For { each, .. } = &line.kind {
                self.homes.extend(each.items.iter().map(|var| (*var, below)));
            }

            let is_while = matches!(line.kind, StmtKind::While { .. });
            let at = if is_while { below } else { inside };
            line.values().into_iter().for_each(|value| self.value(value, at));
            line.blocks().into_iter().for_each(|block| self.block(block, below));
        }
    }

    /// The number of one more loop.
    fn another(&mut self) -> usize {
        self.count += 1;
        self.count
    }

    /// Goes through a value and all that is in it.
    fn value(&mut self, value: &Expr, inside: usize) {
        if inside > 0 {
            self.repeated.insert(place(value));
        }
        if let ExprKind::Local(var) = value.kind {
            self.uses.entry(var).or_default().push((value.span, inside));
        }

        if let ExprKind::CallValue { of, .. } = &value.kind {
            if let (ExprKind::Local(var), 0) = (&of.kind, self.deep) {
                *self.calls.entry(*var).or_default() += 1;
            }
        }

        match &value.kind {
            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                self.each(&one.each, &[&one.element], inside);
            }

            ExprKind::DictComprehension(one) => {
                self.each(&one.each, &[&one.key, &one.value], inside);
            }
            ExprKind::Test(one) => self.each(&one.each, &[&one.condition], inside),

            ExprKind::Sort(one) | ExprKind::Sorted(one) => {
                self.value(&one.list, inside);
                one.reverse.iter().for_each(|value| self.value(value, inside));
                let below = self.another();
                one.key.iter().for_each(|key| self.value(&key.value, below));
            }

            // Whoever has a function may call it often.
            ExprKind::Closure(one) => {
                let below = self.another();
                one.looks.iter().for_each(|value| self.value(value, inside));
                self.deep += 1;
                self.block(&one.body, below);
                one.value.iter().for_each(|value| self.value(value, below));
                self.deep -= 1;
            }
            _ => value.children().into_iter().for_each(|value| self.value(value, inside)),
        }
    }

    /// Goes through something that is made for each item.
    fn each(&mut self, each: &Each, made: &[&Expr], inside: usize) {
        each.source.values().into_iter().for_each(|value| self.value(value, inside));

        let below = self.another();
        self.homes.extend(each.items.iter().map(|var| (*var, below)));
        each.conditions.iter().for_each(|value| self.value(value, below));
        match &each.next {
            Some(inner) => self.each(inner, made, below),
            None => made.iter().for_each(|value| self.value(value, below)),
        }
    }
}

/// The variables that a line gives their first value.
fn given(line: &Stmt) -> Vec<VarId> {
    match &line.kind {
        StmtKind::Declare(var) | StmtKind::Set { var, is_first: true, .. } => vec![*var],
        StmtKind::Unpack { slot, .. } => slot.vars(),
        _ => Vec::new(),
    }
}

/// Where `value` borrows from, when assigned to a borrowed local.
fn origin_of(value: &Expr) -> Option<Origin> {
    match &value.kind {
        ExprKind::Known(inner) | ExprKind::Handled { call: inner, .. } | ExprKind::Some(inner) => {
            origin_of(inner)
        }
        ExprKind::Const(_) | ExprKind::ClassConst { .. } => Some(Origin::Constant),
        ExprKind::Method { method: Method::Get, of, .. } => Some(Origin::Part(of.span)),

        ExprKind::Method { method, of, .. } if is_slice_method(*method) => {
            let kept = of.root().is_some()
                || matches!(of.kind, ExprKind::Const(_) | ExprKind::ClassConst { .. });
            Some(Origin::Slice(kept.then_some(of.span)))
        }

        _ => match value.lends() {
            Some((_, sources)) if sources.len() == 1 => Some(Origin::Part(sources[0].span)),
            _ => value.part_of().map(|of| Origin::Part(of.span)),
        },
    }
}

/// Whether `method` returns a slice of its receiver text or bytes.
fn is_slice_method(method: Method) -> bool {
    matches!(
        method,
        Method::Strip
            | Method::Lstrip
            | Method::Rstrip
            | Method::RemovePrefix
            | Method::RemoveSuffix
    )
}
