//! Nodes that become one when a turn of a loop, or the loop, is over.

use std::collections::{BTreeMap, BTreeSet};

use crate::check::sharing::heap::{Heap, Node, Nodes, Site, Step};
use crate::source::Span;

/// How many objects the check of a loop tells apart as well as it can.
const LARGE: usize = 80;

impl Heap {
    /// Begins the loop at `span`.
    pub fn enter(&mut self, span: Span) {
        self.rename(|node| node.before(span));
    }

    /// Begins a new turn of the loop at `span`.
    pub fn age(&mut self, span: Span) {
        self.results.retain(|site, _| !site.is_in(span));
        self.rename(|node| node.in_next_turn(span).aged(&|site| site.is_in(span)));
    }

    /// Whether it has so many objects that a loop would take long to go through them all.
    pub fn is_large(&self) -> bool {
        self.inside.len() > LARGE
    }

    /// Tells fewer objects apart, among those that were taken out in earlier turns.
    pub fn settle(&mut self) {
        self.rename(|node| node.clone().settled());
    }

    /// Ends the loop.
    pub fn leave(&mut self, is_in: impl Fn(&Site) -> bool) {
        self.rename(|node| node.after(&is_in));
    }

    /// Gives every node the name that `name` says. Several may get the same.
    pub fn rename(&mut self, name: impl Fn(&Node) -> Node) {
        let all = |nodes: &mut Nodes| *nodes = nodes.iter().map(&name).collect();

        self.vars.iter_mut().for_each(all);
        self.sources.iter_mut().for_each(all);
        self.results.values_mut().for_each(all);
        all(&mut self.caller);
        all(&mut self.twice);
        all(&mut self.several);
        all(&mut self.repeating);

        let often = self.often.iter();
        self.often =
            often.map(|(node, step, child)| (name(node), step.clone(), name(child))).collect();

        // What two of them had in common comes more than once in the one they become.
        let mut inside: BTreeMap<Node, BTreeMap<Step, Nodes>> = BTreeMap::new();
        let mut seen: BTreeSet<(Node, Step, Node)> = BTreeSet::new();
        for (node, steps) in std::mem::take(&mut self.inside) {
            let node = name(&node);
            let mine = inside.entry(node.clone()).or_default();

            for (step, children) in steps {
                let there = mine.entry(step.clone()).or_default();
                for child in children {
                    let new = name(&child);
                    if !seen.insert((node.clone(), step.clone(), child)) {
                        self.often.insert((node.clone(), step.clone(), new.clone()));
                    }
                    there.insert(new);
                }
            }
        }
        self.inside = inside;
    }
}
