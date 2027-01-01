//! Choosing a consuming cursor only when the list and the item can change hands.

use std::collections::BTreeSet;

use super::originals::{aliases, unshared};
use crate::homes::{effects, homes, Graph, Homes, Reach, Summaries, Uses};
use crate::program::{Each, ExprKind, Function, Mode, Source, Stmt, StmtKind};
use crate::source::Span;
use crate::steps::{for_views, param_of, Body, Does, Line, Link, Slot, Step};
use crate::types::Type;

/// Read the ordinary, borrowing steps first. Only actual handoffs justify changing the source.
pub fn choose(one: &mut Function, reach: &Reach) {
    let owned = |p: &crate::program::Param| p.mode == Mode::Take && matches!(p.ty, Type::List(_));
    if !one.params.iter().any(owned) || one.is_local {
        return;
    }
    let Ok(body) = for_views(one, true) else { return };
    let graph = Graph::new(&body);
    let targets: Vec<_> = graph.lines.iter().filter_map(|line| handed(line)).collect();
    if targets.is_empty() {
        return;
    }

    let chosen = homes(&body, reach, &effects(&[], reach));
    let candidates = Candidates { body: &body, graph, chosen, targets };
    candidates.select(&mut one.body);
}

/// The input to an actual handoff, independent of which expression caused it.
fn handed(line: &Line) -> Option<Slot> {
    match &line.step {
        Step::Call { does: Does::HandsOver, args, .. } => args.first().copied(),
        _ => None,
    }
}

/// The borrowing version, with all transfers and the names they use.
struct Candidates<'a> {
    body: &'a Body,
    graph: Graph<'a>,
    chosen: Homes,
    targets: Vec<Slot>,
}

impl Candidates<'_> {
    /// Only an ordinary `for` over the complete list can give up its source.
    fn select(&self, lines: &mut [Stmt]) {
        for line in lines {
            match &mut line.kind {
                StmtKind::For { each, body } => {
                    self.consider(each, line.span);
                    self.select(body);
                }
                StmtKind::While { body, .. } | StmtKind::Together(body) => self.select(body),
                StmtKind::If { body, otherwise, .. } => {
                    self.select(body);
                    self.select(otherwise);
                }

                StmtKind::Match { arms, .. } => {
                    arms.iter_mut().for_each(|arm| self.select(&mut arm.body));
                }
                StmtKind::Try(one) => {
                    self.select(&mut one.body);
                    one.handlers.iter_mut().for_each(|handler| self.select(&mut handler.body));
                    self.select(&mut one.finally);
                }
                _ => {}
            }
        }
    }

    /// The list must be the original and the handoff must be of this item, not another item or field.
    fn consider(&self, each: &mut Each, span: Span) {
        let (Source::List(of), [item]) = (&mut each.source, each.items.as_slice()) else { return };
        let (ExprKind::Local(root), Type::List(element)) = (&of.kind, &of.ty) else { return };
        let Some(input) = param_of(&self.body.slots, *root) else { return };
        if !self.body.slots[input].is_own
            || matches!(element.held(), Type::Maybe(_))
            || !element.held().can_be_own()
        {
            return;
        }

        let names = aliases(&self.graph.lines, *item);
        if !self.targets.iter().any(|slot| names.contains(slot)) {
            return;
        }
        let list = aliases(&self.graph.lines, *root);
        if self.last(&list, span) && unshared(&self.chosen, &list, &self.graph, &Summaries::new()) {
            of.kind = ExprKind::Give(Box::new(of.clone()));
        }
    }

    /// Look down every path after entering this loop, excluding the cursor's own reads.
    fn last(&self, list: &BTreeSet<Slot>, span: Span) -> bool {
        let start = self
            .graph
            .lines
            .iter()
            .find(|line| line.span == span && matches!(line.step, Step::Loop { .. }));
        let Some(start) = start else { return false };
        let mut work = self.graph.next[start.number].clone();
        let mut seen = BTreeSet::new();

        while let Some(index) = work.pop() {
            if index < start.number {
                return false;
            }
            if index == start.number || !seen.insert(index) {
                continue;
            }

            let line = self.graph.lines[index];
            if !cursor(line, span) {
                let uses = Uses::of(self.body, &line.step);
                if uses.wants.iter().any(|(slot, _)| list.contains(slot)) {
                    return false;
                }
            }
            work.extend(&self.graph.next[index]);
        }
        true
    }
}

/// Reading the length and the current item are both replaced by `next` on the consuming cursor.
fn cursor(line: &Line, span: Span) -> bool {
    line.span == span
        && match &line.step {
            Step::Call { does: Does::Count, .. } => true,
            Step::Name { place, .. } => matches!(place.path.as_slice(), [Link::Item(_)]),
            _ => false,
        }
}
