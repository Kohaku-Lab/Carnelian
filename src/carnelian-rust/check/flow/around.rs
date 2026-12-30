//! Loops around a line that changes what they go through.

use crate::check::checker::Checker;
use crate::check::flow::{Gone, Loop};
use crate::check::sharing::{Change, Nodes, Step};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::VarId;
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// What is wrong when a loop around goes through something that changes. A loop over a list that is over
    /// behind this line does not see it.
    pub fn gone_through(
        &mut self,
        root: VarId,
        changed: &Nodes,
        how: Change,
        written: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        for at in 0..self.loops.len() {
            let around = &self.loops[at];
            let wrong = self.disturbed(around, root, changed, how, written, span);
            let is_list = |gone: &Gone| matches!(gone.place.ty, Type::List(_));

            if around.is_ending && around.places.iter().all(is_list) {
                self.loops[at].put_off.extend(wrong);
            } else if wrong.is_some() {
                return wrong;
            }
        }
        None
    }

    /// What is wrong when this loop goes through something that changes.
    fn disturbed(
        &self,
        around: &Loop,
        root: VarId,
        changed: &Nodes,
        how: Change,
        written: &str,
        span: Span,
    ) -> Option<Diagnostic> {
        let message = format!("this changes `{written}` while a loop goes through it");
        let wrong = Diagnostic::new(Kind::Type, span, message);

        for (at, gone) in around.places.iter().enumerate() {
            let source = &self.state.heap.sources[around.base + at];
            let is_kept = match how {
                Change::Entry { exists: true, .. } if gone.is_keys => true,
                Change::Entry { key: Some(key), .. } => around.from.iter().any(|&(item, index)| {
                    let keys = &around.places[index - around.base];
                    item == key && keys.is_keys && keys.place.span == gone.place.span
                }),
                _ => false,
            };

            if !is_kept && !source.is_disjoint(changed) {
                return Some(match gone.place.ty {
                    Type::Dict(..) => wrong.or("go through a list of the keys", "in list(d):"),
                    Type::Set(_) => wrong.or("go through a list of it", "in list(s):"),
                    _ => wrong.or("go through a list of its own", "in xs[:]:"),
                });
            }
            if !gone.is_keys && self.is_coming(around, around.base + at, root, changed) {
                return Some(wrong.or("go through a copy of everything", "in clone(xs):"));
            }
        }

        None
    }

    /// Whether one of these objects is in an item of a loop that is still to come, and the loop
    /// looks at its items.
    fn is_coming(&self, around: &Loop, source: usize, root: VarId, changed: &Nodes) -> bool {
        let heap = &self.state.heap;
        let item = around.from.iter().find(|(_, at)| *at == source).map(|(item, _)| *item);

        let is_other = around.items.contains(&root) && item != Some(root);
        let is_part = |one: &VarId| item.is_some_and(|item| self.above(*one).contains(&item));
        let is_used = around.items.iter().any(|one| is_part(one) && self.is_used_in(around, *one));
        if !is_used && !is_other {
            return false;
        }

        let mut coming = heap.step(&heap.sources[source], &Step::Item);
        if let Some(item) = item {
            coming.retain(|node| !heap.vars[item].contains(node));
        }
        !heap.reach(&coming).is_disjoint(changed)
    }
}
