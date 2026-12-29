//! One object, taken out of several.

use std::collections::BTreeMap;

use crate::check::sharing::heap::{Heap, Node, Nodes, Site, Step};

impl Heap {
    /// Takes the next object of a loop, which is none that was taken before unless it is there twice.
    pub fn focus_next(&mut self, from: &Nodes, site: Site) -> Nodes {
        let is_next = |node: &&Node| !node.is_past_at(site) || self.twice.contains(*node);
        let from = from.iter().filter(is_next).cloned().collect();
        self.focus(&from, site)
    }

    /// Takes one object at `site` out of those that `from` stands for, and gives it. Whoever may
    /// have had it may have it still.
    pub fn focus(&mut self, from: &Nodes, site: Site) -> Nodes {
        let below = self.reach(from);
        let twins: BTreeMap<Node, Node> =
            below.iter().map(|node| (node.clone(), node.twin(site))).collect();
        self.note_several(from, &twins);

        // Everybody around may have the twin.
        let more = |nodes: &mut Nodes| {
            let twins: Vec<Node> = nodes.iter().filter_map(|one| twins.get(one)).cloned().collect();
            nodes.extend(twins);
        };
        self.vars.iter_mut().for_each(more);
        self.sources.iter_mut().for_each(more);
        self.results.values_mut().for_each(more);
        more(&mut self.caller);

        let shared = self.twice.clone();
        more(&mut self.twice);
        more(&mut self.repeating);
        for (node, steps) in &mut self.inside {
            if !below.contains(node) {
                steps.values_mut().for_each(more);
            }
        }

        // What is in the twin are twins too. Only what is there twice is also in the others.
        for node in &below {
            let Some(steps) = self.inside.get(node).cloned() else {
                continue;
            };
            for (step, children) in steps {
                let twin = &twins[node];
                let shared: Nodes = children.intersection(&shared).cloned().collect();
                let mut inner: Nodes = children.iter().map(|child| twins[child].clone()).collect();
                let outer: Nodes = shared.iter().map(|child| twins[child].clone()).collect();
                inner.extend(shared);

                self.put(twin, &step, inner);
                self.put(node, &step, outer);
            }
        }
        self.often_too(&twins);

        from.iter().map(|node| twins[node].clone()).collect()
    }

    /// Notes which twins stand for several objects: those behind an item of what was taken out.
    fn note_several(&mut self, from: &Nodes, twins: &BTreeMap<Node, Node>) {
        let mut one = from.clone();
        let mut open: Vec<Node> = from.iter().cloned().collect();

        while let Some(node) = open.pop() {
            for (step, children) in self.inside.get(&node).into_iter().flatten() {
                let is_field = matches!(step, Step::Field(_));
                let new = children.iter().filter(|child| is_field && one.insert((*child).clone()));
                open.extend(new.cloned());
            }
        }

        let several = twins.iter().filter(|(node, _)| !one.contains(node));
        self.several.extend(several.map(|(_, twin)| twin.clone()));
    }

    /// Notes for the twins where the same object may be more than once.
    fn often_too(&mut self, twins: &BTreeMap<Node, Node>) {
        let twin = |node: &Node| twins.get(node).unwrap_or(node).clone();

        let more = self.often.iter().flat_map(|(node, step, child)| {
            [(twin(node), step.clone(), twin(child)), (node.clone(), step.clone(), twin(child))]
        });
        let more: Vec<_> = more.collect();
        self.often.extend(more);
    }
}
