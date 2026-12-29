//! Objects in two places of one tree.

use std::collections::BTreeMap;

use crate::check::sharing::heap::{Heap, Nodes, Step};

impl Heap {
    /// Notes what two trees that become one have in common.
    pub fn overlap(&mut self, first: &Nodes, second: &Nodes) {
        let (first, second) = (self.reach(first), self.reach(second));
        self.twice.extend(first.intersection(&second).cloned());
    }

    /// The nodes that are in two places of the tree below `roots`.
    pub fn doubled(&self, roots: &Nodes) -> Nodes {
        let tree = self.reach(roots);

        // How many ways lead to each.
        let mut ways: BTreeMap<_, usize> = roots.iter().map(|root| (root, 1)).collect();
        for node in &tree {
            for (step, children) in self.inside.get(node).into_iter().flatten() {
                for child in children {
                    let is_often =
                        self.often.contains(&(node.clone(), step.clone(), child.clone()));
                    *ways.entry(child).or_default() += if is_often { 2 } else { 1 };
                }
            }
        }

        let is_doubled = |node: &&_| ways.get(*node).is_some_and(|count| *count > 1);
        let repeating = tree.intersection(&self.repeating).cloned().collect();
        let repeated = self.step(&repeating, &Step::Item);
        self.twice.iter().filter(is_doubled).cloned().chain(repeated).collect()
    }

    /// Whether a change of `changed` in the tree below `roots` is one in two places of it.
    pub fn is_doubled(&self, roots: &Nodes, changed: &Nodes) -> bool {
        let doubled = self.doubled(roots);
        !doubled.is_empty() && !self.reach(&doubled).is_disjoint(changed)
    }
}
