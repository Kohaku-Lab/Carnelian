//! Loops that make something of each item.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign, Stmt, StmtKind};
use crate::lower::values::collections::lists::is_owned_temp;
use crate::lower::values::{Hold, Rep};
use crate::program::{
    self, Comprehension, DictComprehension, Each, ExprKind, Logic, Source, Test, VarId,
};
use crate::source::Span;

impl Lowerer<'_> {
    /// The list as one value.
    pub fn block_of(&mut self, made: &Comprehension, hold: Hold) -> Expr {
        if let Some(count) = same_number(made) {
            return Expr::Filled { item: Box::new(self.owned(&made.element)), count };
        }

        let out = self.plan.free("out");
        let lines = self.build(made, &out, hold);
        in_a_block(lines, Expr::Name(out), made.element.span)
    }

    /// The lines that build the list `name`, which holds its items as the variable does.
    pub fn new_list(&mut self, var: VarId, made: &Comprehension, name: &str) -> Vec<StmtKind> {
        let hold = match self.plan.is_view(var) {
            true if self.lends == Some(true) => Hold::Lent,
            true => Hold::Seen,
            false => Hold::Own,
        };

        let mut lines = self.build(made, name, hold);
        if let [StmtKind::Collect { mutable, .. }] = &mut lines[..] {
            *mutable = self.plan.changes(var);
        }
        lines
    }

    /// The lines that build the list under the name `out`.
    pub fn build(&mut self, made: &Comprehension, out: &str, hold: Hold) -> Vec<StmtKind> {
        let taken = (hold == Hold::Own && made.each.next.is_none())
            .then(|| self.taken_items(made))
            .flatten();
        let by_value = taken.is_some();
        self.chain = by_value.then_some("into_iter");

        let turns = self.turns(&made.each, &[&made.element], made.element.span, taken, |this| {
            let element = match hold {
                Hold::Own if by_value => this.plain(&made.element),
                Hold::Own => this.owned(&made.element),
                Hold::Seen => this.read(&made.element),
                Hold::Lent => this.read_exactly(&made.element),
            };
            vec![StmtKind::Value(Expr::name(out).method("push", vec![element]))]
        });

        let items = self
            .whole(made, &turns)
            .or_else(|| self.collected(&made.each, &[&made.element], &turns));
        gathered(out, ("Vec<_>", Expr::NoItems), items, turns, made.element.span)
    }

    /// Moves items through a filter on a list or set that is temporary or no longer needed.
    fn taken_items(&mut self, made: &Comprehension) -> Option<(String, Expr)> {
        let (Source::List(of) | Source::Set(of)) = &made.each.source else { return None };
        let ExprKind::Local(item) = made.element.kind else { return None };
        if made.each.items != [item]
            || made.element.ty.is_plain()
            || of.lends().is_some()
            || of.cut_text().is_some()
            || self.plan.changes(item)
        {
            return None;
        }

        if !self.can_take(of) {
            return None;
        }

        let list = self.plain(of).as_array();
        self.reps[item] = Rep::Place;
        Some((self.plan.rust(item), list))
    }

    /// Whether a list is new, or in a variable that nothing needs after this.
    pub(super) fn can_take(&self, of: &program::Expr) -> bool {
        is_owned_temp(of)
            || matches!(of.kind, ExprKind::Local(v) if self.reps[v] == Rep::Place)
                && !self.holds_references(of)
                && self.plan.is_last(of)
                && !self.is_drop_field(of)
    }

    /// The dict as one value.
    pub fn dict_of(&mut self, made: &DictComprehension) -> Expr {
        let (out, span) = (self.plan.free("out"), made.key.span);
        let turns = self.turns(&made.each, &[&made.key, &made.value], span, None, |this| {
            let entry = vec![this.owned(&made.key), this.owned(&made.value)];
            vec![StmtKind::Value(Expr::name(&out).method("insert", entry))]
        });

        let items = self.collected(&made.each, &[&made.key, &made.value], &turns);
        let empty = ("carnelian_std::Dict<_, _>", Expr::NoEntries);
        in_a_block(gathered(&out, empty, items, turns, span), Expr::Name(out), span)
    }

    /// The set as one value.
    pub fn set_of(&mut self, made: &Comprehension) -> Expr {
        let (out, span) = (self.plan.free("out"), made.element.span);
        let turns = self.turns(&made.each, &[&made.element], span, None, |this| {
            let member = vec![this.owned(&made.element)];
            vec![StmtKind::Value(Expr::name(&out).method("insert", member))]
        });

        let items = self.collected(&made.each, &[&made.element], &turns);
        let empty = ("carnelian_std::Set<_>", Expr::NoMembers);
        in_a_block(gathered(&out, empty, items, turns, span), Expr::Name(out), span)
    }

    /// Whether something holds for one item, or for all of them.
    pub fn test(&mut self, test: &Test) -> Expr {
        let mut can_leave = test.each.next.is_some()
            || test.each.source.may_fail()
            || test.each.slots.iter().any(program::Slot::has_list);

        let values = test.each.conditions.iter().chain([&test.condition]);
        for value in values {
            can_leave |= value.waits();
            value.walk(&mut |one| {
                can_leave |= matches!(one.kind, ExprKind::Handled { .. } | ExprKind::Leave(..));
            });
        }
        match can_leave {
            true => self.test_by_lines(test),
            false => self.test_by_closure(test),
        }
    }

    /// `source.any(|item| condition)`, or `all`.
    fn test_by_closure(&mut self, test: &Test) -> Expr {
        let (used, changed) = seen(&test.each, &[&test.condition]);
        let (pattern, source) = self.walk_chained(&test.each, &used, &changed);

        let mut value = self.plain(&test.condition);
        for condition in test.each.conditions.iter().rev() {
            let condition = self.plain(condition);
            value = match test.is_all {
                true => Expr::binary(condition.turned(), Sign::Logic(Logic::Or), value),
                false => Expr::binary(condition, Sign::Logic(Logic::And), value),
            };
        }

        let closure = Expr::Closure { params: vec![pattern], value: Box::new(value) };
        source.method(if test.is_all { "all" } else { "any" }, vec![closure])
    }

    /// The same as a loop, which can leave the function.
    fn test_by_lines(&mut self, test: &Test) -> Expr {
        let (label, span) = (self.plan.fresh("found"), test.condition.span);
        let turns = self.turns(&test.each, &[&test.condition], span, None, |this| {
            let mut condition = this.plain(&test.condition);
            if test.is_all {
                condition = condition.turned();
            }
            let value = Some(Box::new(Expr::Bool(!test.is_all)));
            let leave = Expr::Leave { label: label.clone(), value };
            let body = vec![Stmt { kind: StmtKind::Value(leave), span }];
            vec![StmtKind::If { condition, body, otherwise: Vec::new() }]
        });

        let end = Some(Box::new(Expr::Bool(test.is_all)));
        Expr::Labelled { label, body: vec![Stmt { kind: turns, span }], end }
    }

    /// The loops and filters around a comprehension's result, from the outermost inwards.
    pub fn turns(
        &mut self,
        each: &Each,
        values: &[&program::Expr],
        span: Span,
        taken: Option<(String, Expr)>,
        steps: impl FnOnce(&mut Self) -> Vec<StmtKind>,
    ) -> StmtKind {
        let (pattern, source) = taken.unwrap_or_else(|| {
            let (used, changed) = seen(each, values);
            self.walk(each, &used, &changed)
        });
        let first = std::mem::take(&mut self.first);

        let lines = match &each.next {
            None => steps(self),
            Some(next) => vec![self.turns(next, values, span, None, steps)],
        };
        let lines = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        let body = self.when(&each.conditions, lines);
        let body = Self::with_first(first, body, span);
        StmtKind::For { label: None, pattern, source, body }
    }
}

/// `let mut name = value;`
pub fn new(name: &str, value: Expr) -> StmtKind {
    StmtKind::Let { mutable: true, name: name.to_owned(), ty: None, value: Some(value) }
}

/// The lines that fill what is `empty` at first, whose type is said with it, or the one line that collects `items`.
fn gathered(
    name: &str,
    (ty, empty): (&'static str, Expr),
    items: Option<Expr>,
    turns: StmtKind,
    span: Span,
) -> Vec<StmtKind> {
    let lines = vec![new(name, empty), turns];
    let Some(items) = items else {
        return lines;
    };

    let name = name.to_owned();
    let lines = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
    vec![StmtKind::Collect { mutable: false, name, ty, items, is_known: false, lines }]
}

/// `{ lines value }`
pub fn in_a_block(lines: Vec<StmtKind>, value: Expr, span: Span) -> Expr {
    let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
    Expr::Block { body, value: Box::new(value) }
}

/// The variables that these values and the conditions look at, and the places they change.
fn seen(each: &Each, values: &[&program::Expr]) -> (HashSet<program::VarId>, Vec<program::Expr>) {
    let nested = each.next.as_ref().map_or_else(Vec::new, |inner| inner.values());
    let all = || each.conditions.iter().chain(nested.iter().copied()).chain(values.iter().copied());
    let used = all().flat_map(program::Expr::vars).collect();
    let changed = all().flat_map(program::Expr::changed_places).cloned().collect();
    (used, changed)
}

/// How often `[0 for _ in range(16)]` has its number, if it is such a list.
fn same_number(made: &Comprehension) -> Option<i64> {
    let Source::Range { from: None, to, step: None } = &made.each.source else {
        return None;
    };

    let element = match &made.element.kind {
        ExprKind::Narrowed(inner) => &inner.kind,
        kind => kind,
    };

    let is_number = matches!(element, ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Bool(_));
    match to.kind {
        ExprKind::Int(count @ 0..)
            if is_number && made.each.conditions.is_empty() && made.each.next.is_none() =>
        {
            Some(count)
        }
        _ => None,
    }
}
