//! What is made by going through something.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign, Stmt, StmtKind};
use crate::lower::values::Hold;
use crate::program::{self, Comprehension, DictComprehension, Each, ExprKind, Logic, Test};
use crate::lower::values::Rep;
use crate::program::{self, Comprehension, DictComprehension, Each, ExprKind, Logic, Source, Test};
use crate::source::Span;

impl Lowerer<'_> {
    /// The list as one value.
    pub fn block_of(&mut self, made: &Comprehension, hold: Hold) -> Expr {
        let out = self.plan.free("out");
        let lines = self.build(made, &out, hold);
        in_a_block(lines, Expr::Name(out), made.element.span)
    }

    /// The lines that build the list under the name `out`.
    pub fn build(&mut self, made: &Comprehension, out: &str, hold: Hold) -> Vec<StmtKind> {
        let (pattern, source) = self.walk_for(&made.each, &[&made.element]);
        let first = std::mem::take(&mut self.first);

        let element = match hold {
            Hold::Own => self.owned(&made.element),
            Hold::Seen => self.read(&made.element),
            Hold::Lent => self.read_exactly(&made.element),
    /// The lines that build the list under the name `out`. A view holds references.
    pub fn build(&mut self, made: &Comprehension, out: &str, is_view: bool) -> Vec<StmtKind> {
        let taken = self.taken_items(made, is_view);
        let by_value = taken.is_some();
        let (pattern, source) =
            taken.unwrap_or_else(|| self.walk_for(&made.each, &[&made.element]));
        let first = std::mem::take(&mut self.first);

        let element = match (is_view, by_value) {
            (true, _) => self.read(&made.element),
            (_, true) => self.plain(&made.element),
            _ => self.owned(&made.element),
        };
        let push = StmtKind::Value(Expr::name(out).method("push", vec![element]));

        let line = Stmt { kind: push, span: made.element.span };
        let body = self.when(&made.each.conditions, vec![line]);
        let body = Self::with_first(first, body, made.element.span);
        vec![new(out, Expr::NoItems), StmtKind::For { label: None, pattern, source, body }]
    }

    /// Moves items through a filter on a list that a call just made.
    fn taken_items(&mut self, made: &Comprehension, is_view: bool) -> Option<(String, Expr)> {
        let Source::List(of) = &made.each.source else { return None };
        let ExprKind::Local(item) = made.element.kind else { return None };
        if is_view
            || made.each.items != [item]
            || made.element.ty.is_plain()
            || self.plan.changes(item)
        {
            return None;
        }

        if !matches!(
            of.kind,
            ExprKind::Call { .. }
                | ExprKind::CallMethod { .. }
                | ExprKind::Comprehension(_)
                | ExprKind::Join { .. }
                | ExprKind::List(_)
        ) {
            return None;
        }

        let list = self.plain(of);
        self.reps[item] = Rep::Place;
        Some((self.plan.rust(item), list))
    }

    /// The dict as one value.
    pub fn dict_of(&mut self, made: &DictComprehension) -> Expr {
        let (out, span) = (self.plan.free("out"), made.key.span);
        let (pattern, source) = self.walk_for(&made.each, &[&made.key, &made.value]);
        let first = std::mem::take(&mut self.first);

        let entry = vec![self.owned(&made.key), self.owned(&made.value)];
        let insert = StmtKind::Value(Expr::name(&out).method("insert", entry));

        let body = self.when(&made.each.conditions, vec![Stmt { kind: insert, span }]);
        let body = Self::with_first(first, body, span);
        let lines =
            vec![new(&out, Expr::NoEntries), StmtKind::For { label: None, pattern, source, body }];
        in_a_block(lines, Expr::Name(out), span)
    }

    /// The set as one value.
    pub fn set_of(&mut self, made: &Comprehension) -> Expr {
        let (out, span) = (self.plan.free("out"), made.element.span);
        let (pattern, source) = self.walk_for(&made.each, &[&made.element]);
        let first = std::mem::take(&mut self.first);

        let member = vec![self.owned(&made.element)];
        let insert = StmtKind::Value(Expr::name(&out).method("insert", member));
        let body = self.when(&made.each.conditions, vec![Stmt { kind: insert, span }]);
        let body = Self::with_first(first, body, span);
        let turns = StmtKind::For { label: None, pattern, source, body };
        in_a_block(vec![new(&out, Expr::NoMembers), turns], Expr::Name(out), span)
    }

    /// Whether something holds for one item, or for all of them.
    pub fn test(&mut self, test: &Test) -> Expr {
        let mut can_leave = test.each.source.may_fail();
        let values = test.each.conditions.iter().chain([&test.condition]);
        for value in values {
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
        let (found, span) = (self.plan.free("found"), test.condition.span);
        let (pattern, source) = self.walk_for(&test.each, &[&test.condition]);
        let first = std::mem::take(&mut self.first);

        let mut condition = self.plain(&test.condition);
        if test.is_all {
            condition = condition.turned();
        }
        let line = |kind| Stmt { kind, span };
        let decided =
            StmtKind::Assign { place: Expr::name(&found), value: Expr::Bool(!test.is_all) };
        let body = vec![line(decided), line(StmtKind::Break)];
        let decide = line(StmtKind::If { condition, body, otherwise: Vec::new() });

        let body = self.when(&test.each.conditions, vec![decide]);
        let body = Self::with_first(first, body, span);
        let begin = new(&found, Expr::Bool(test.is_all));
        let lines = vec![begin, StmtKind::For { label: None, pattern, source, body }];
        in_a_block(lines, Expr::Name(found), span)
    }

    /// The head of the loop for `each`, inside of which these values are worked out.
    pub(super) fn walk_for(&mut self, each: &Each, values: &[&program::Expr]) -> (String, Expr) {
        let (used, changed) = seen(each, values);
        self.walk(each, &used, &changed)
    }
}

/// `let mut name = value;`
pub(super) fn new(name: &str, value: Expr) -> StmtKind {
    StmtKind::Let { mutable: true, name: name.to_owned(), ty: None, value: Some(value) }
}

/// `{ lines value }`
pub(super) fn in_a_block(lines: Vec<StmtKind>, value: Expr, span: Span) -> Expr {
    let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
    Expr::Block { body, value: Box::new(value) }
}

/// The variables that these values and the conditions look at, and the places they change.
fn seen(each: &Each, values: &[&program::Expr]) -> (HashSet<program::VarId>, Vec<program::Expr>) {
    let all = || each.conditions.iter().chain(values.iter().copied());
    let used = all().flat_map(program::Expr::vars).collect();
    let changed = all().flat_map(program::Expr::changed_places).cloned().collect();
    (used, changed)
}
