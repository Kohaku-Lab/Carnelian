//! Lists, dicts and sets that an iterator of Rust collects, where nothing leaves before the end.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Sign, Stmt, StmtKind};
use crate::lower::values::Rep;
use crate::program::{self, Comprehension, Each, ExprKind, Logic, Slot, Source};

impl Lowerer<'_> {
    /// What an iterator collects for the loop `turns`, which makes something of these `values` for each item.
    pub(super) fn collected(
        &mut self,
        each: &Each,
        values: &[&program::Expr],
        turns: &StmtKind,
    ) -> Option<Expr> {
        let StmtKind::For { pattern, source, body, .. } = turns else {
            return None;
        };
        let mut parts = each.conditions.iter().chain(values.iter().copied());
        if can_leave(each, values)
            || pattern.contains("mut ")
            || parts.any(|part| self.is_apart(part, values[0]))
        {
            return None;
        }

        // An item that is no reference moves, so that a condition cannot have it before.
        let (condition, element) = added(body)?;
        let is_borrowed = each.items.iter().all(|item| self.reps[*item] != Rep::Place);
        let method = same_item(pattern, &element).filter(|method| method.is_none() || is_borrowed);

        let source = match (self.chain, source) {
            (None, source) => source.clone(),
            (Some(by), Expr::Borrow(list)) => list.clone().method(by, vec![]),
            (Some(by), list) => list.clone().method(by, vec![]),
        };
        let items = match (condition, method) {
            (None, method) => mapped(source, pattern, method, &element),
            (Some(condition), Some(method)) if is_borrowed => {
                filtered(source, pattern, method, condition)
            }
            (Some(condition), None) if is_borrowed && asks_and_gives(each, values) => {
                let is_copied = pattern.starts_with('&');
                let items = filtered(source, pattern, is_copied.then_some("copied"), condition);
                mapped(items, pattern.trim_start_matches('&'), None, &element)
            }
            _ => return None,
        };
        Some(items.method("collect", vec![]))
    }

    /// The items of another list, all of them: that list itself if nobody else needs it, or a copy.
    pub(super) fn whole(&mut self, made: &Comprehension, turns: &StmtKind) -> Option<Expr> {
        let (Source::List(of), StmtKind::For { pattern, source: list, body, .. }) =
            (&made.each.source, turns)
        else {
            return None;
        };
        let (None, element) = added(body)? else {
            return None;
        };
        if can_leave(&made.each, &[&made.element]) || pattern.contains("mut ") {
            return None;
        }

        let method = same_item(pattern, &element)?;
        let is_borrowed = made.each.items.iter().all(|item| self.reps[*item] != Rep::Place);
        let (by, method) = (self.chain?, method.unwrap_or_default());
        let own = match list {
            Expr::Borrow(own) => Some(&**own),
            _ => None,
        };
        match (by, method, own) {
            ("into_iter", "", _) if !is_borrowed => Some(match list {
                Expr::Array(items) => Expr::Items(items.clone()),
                list => list.clone(),
            }),
            ("iter", "copied", Some(Expr::Array(items))) => Some(Expr::Items(items.clone())),
            ("iter", "copied", Some(own)) if self.can_take(of) => Some(own.clone()),

            // Each of the other items has been told of.
            ("iter", "cloned", _) => Some(own.unwrap_or(list).clone().method("to_vec", vec![])),
            ("iter", "copied", _) if !self.is_apart(of, &made.element) => {
                self.note(of);
                Some(own.unwrap_or(list).clone().method("to_vec", vec![]))
            }
            _ => None,
        }
    }

    /// Whether two values begin on lines of their own. A line of Rust says one line of the program, which is
    /// where it stops.
    fn is_apart(&self, one: &program::Expr, other: &program::Expr) -> bool {
        let [one, other] = [one, other].map(|value| {
            let (file, at) = self.resolve_span(value.span);
            file.place(at.start).line
        });
        one != other
    }
}

/// The condition around the line that adds an item, and that item. The one of a dict is a key with a value.
fn added(mut lines: &[Stmt]) -> Option<(Option<Expr>, Expr)> {
    let mut condition: Option<Expr> = None;
    while let [Stmt { kind: StmtKind::If { condition: next, body, .. }, .. }] = lines {
        condition = Some(match condition {
            Some(all) => Expr::binary(all, Sign::Logic(Logic::And), next.clone()),
            None => next.clone(),
        });
        lines = body;
    }

    let [Stmt { kind: StmtKind::Value(Expr::Method { args, .. }), .. }] = lines else {
        return None;
    };
    Some(match &args[..] {
        [item] => (condition, item.clone()),
        parts => (condition, Expr::Tuple(parts.to_vec())),
    })
}

/// Whether the conditions and the values both look at each part of an item, so that no name is for nothing.
fn asks_and_gives(each: &Each, values: &[&program::Expr]) -> bool {
    let asked: HashSet<_> = each.conditions.iter().flat_map(program::Expr::vars).collect();
    let given: HashSet<_> = values.iter().flat_map(|value| value.vars()).collect();
    each.items.iter().all(|item| asked.contains(item) && given.contains(item))
}

/// Each item as `element` has it.
fn mapped(source: Expr, pattern: &str, method: Option<Option<&str>>, element: &Expr) -> Expr {
    match method {
        Some(method) => method.map_or(source.clone(), |method| source.method(method, vec![])),
        None => {
            let params = vec![pattern.to_owned()];
            let closure = Expr::Closure { params, value: Box::new(element.clone()) };
            source.method("map", vec![closure])
        }
    }
}

/// The items that a condition holds for.
fn filtered(source: Expr, pattern: &str, method: Option<&str>, condition: Expr) -> Expr {
    let params = vec![format!("&{}", pattern.trim_start_matches('&'))];
    let test = Expr::Closure { params, value: Box::new(condition) };

    match method {
        Some("copied") => source.method("copied", vec![]).method("filter", vec![test]),
        Some(method) => source.method("filter", vec![test]).method(method, vec![]),
        None => source.method("filter", vec![test]),
    }
}

/// Whether `element` is the item itself, and by which method if the iterator only refers to it.
fn same_item(pattern: &str, element: &Expr) -> Option<Option<&'static str>> {
    match element {
        Expr::Name(name) if name == pattern => Some(None),
        Expr::Name(name) if pattern.strip_prefix('&') == Some(name) => Some(Some("copied")),
        Expr::Method { on, name, args } if name == "clone" && args.is_empty() => {
            matches!(&**on, Expr::Name(name) if name == pattern).then_some(Some("cloned"))
        }
        _ => None,
    }
}

/// Whether something may leave before the last item, change what is around, or need lines of its own.
fn can_leave(each: &Each, values: &[&program::Expr]) -> bool {
    let is_simple =
        each.next.is_none() && !each.source.may_fail() && !each.slots.iter().any(Slot::has_list);
    if !is_simple {
        return true;
    }

    each.conditions.iter().chain(values.iter().copied()).any(|value| {
        let mut leaves = value.waits() || !value.changed_places().is_empty();
        value.walk(&mut |one| {
            leaves |= matches!(one.kind, ExprKind::Handled { .. } | ExprKind::Leave(..));
        });
        leaves
    })
}
