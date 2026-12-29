//! Objects, and what is in them.

use std::collections::{BTreeMap, BTreeSet};

use crate::check::sharing::heap::{Node, Site, Step};

/// Several nodes.
pub type Nodes = BTreeSet<Node>;

/// The objects at a line.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Heap {
    /// What each variable may be.
    pub vars: Vec<Nodes>,
    /// What the caller has, and does not expect to change.
    pub caller: Nodes,
    /// What each loop around goes through, from the outside in.
    pub sources: Vec<Nodes>,
    /// What each call on this line gives, by where it stands.
    pub results: BTreeMap<Site, Nodes>,
    /// What may be in each object.
    pub inside: BTreeMap<Node, BTreeMap<Step, Nodes>>,
    /// The objects that may be in two places of one tree.
    pub twice: Nodes,
    /// The steps that may lead to the same object more than once.
    pub often: BTreeSet<(Node, Step, Node)>,
    /// The lists that a function lends which may have the same item more than once.
    pub repeating: Nodes,
    /// Nodes that stand for several objects, although their names do not say so.
    pub several: Nodes,
}

impl Heap {
    /// What may be one step inside of these.
    pub fn step(&self, from: &Nodes, step: &Step) -> Nodes {
        let inside = from.iter().filter_map(|node| self.inside.get(node)?.get(step));
        let hidden = from.iter().filter(|node| node.is_hidden());
        inside.flatten().chain(hidden).cloned().collect()
    }

    /// These and everything inside of them.
    pub fn reach(&self, from: &Nodes) -> Nodes {
        let mut found = from.clone();
        let mut open: Vec<Node> = from.iter().cloned().collect();

        while let Some(node) = open.pop() {
            for child in self.inside.get(&node).into_iter().flat_map(BTreeMap::values).flatten() {
                if found.insert(child.clone()) {
                    open.push(child.clone());
                }
            }
        }
        found
    }

    /// Whether a node stands for one object.
    pub fn is_one(&self, node: &Node) -> bool {
        node.is_one() && !self.several.contains(node)
    }

    /// Adds what may be one step inside of a node. What is there already may be there twice, unless
    /// it is a field of one object. What comes from a list that repeats may come again.
    pub fn add(&mut self, node: &Node, step: &Step, more: &Nodes) {
        let repeated = self.step(&self.repeating, &Step::Item);
        self.twice.extend(repeated.intersection(more).cloned());

        let is_single = self.is_one(node) && matches!(step, Step::Field(_));
        let there = self.inside.entry(node.clone()).or_default().entry(step.clone()).or_default();

        for one in more {
            if !there.insert(one.clone()) && !is_single {
                self.often.insert((node.clone(), step.clone(), one.clone()));
            }
        }
    }

    /// Adds nodes one step inside of another, which are not there twice because of that.
    pub fn put(&mut self, node: &Node, step: &Step, more: Nodes) {
        let steps = self.inside.entry(node.clone()).or_default();
        steps.entry(step.clone()).or_default().extend(more);
    }

    /// The items of these lists that may be there more than once.
    pub fn often_in(&self, lists: &Nodes) -> Nodes {
        let is_item =
            |(node, step, _): &&(Node, Step, Node)| *step == Step::Item && lists.contains(node);
        self.often.iter().filter(is_item).map(|(.., child)| child.clone()).collect()
    }

    /// Notes that the items which come from such a list are now twice where they went.
    pub fn repeat(&mut self, lists: &Nodes) -> Nodes {
        let repeating = lists.intersection(&self.repeating).cloned().collect();
        let items = self.step(&repeating, &Step::Item);
        self.twice.extend(items.iter().cloned());
        items
    }

    /// Begins an object that is new.
    pub fn begin(&mut self, node: &Node) {
        self.inside.insert(node.clone(), BTreeMap::new());
        self.often.retain(|(from, ..)| from != node);
        self.several.remove(node);
        self.repeating.remove(node);
    }

    /// Begins a new line, for which nobody has the values that no name got.
    pub fn begin_line(&mut self) {
        self.results.clear();
        if !self.repeating.is_empty() {
            self.clean();
        }
    }

    /// Forgets the objects that nobody has any more.
    pub fn clean(&mut self) {
        let roots = self.vars.iter().chain(&self.sources).chain(self.results.values());
        let roots: Nodes = roots.chain([&self.caller]).flatten().cloned().collect();
        let known = self.reach(&roots);

        self.inside.retain(|node, _| known.contains(node));
        self.twice.retain(|node| known.contains(node));
        self.several.retain(|node| known.contains(node));
        self.repeating.retain(|node| known.contains(node));
        self.often.retain(|(node, _, child)| known.contains(node) && known.contains(child));
    }

    /// Forgets what is one step inside of a node.
    pub fn clear(&mut self, node: &Node, step: &Step) {
        if let Some(steps) = self.inside.get_mut(node) {
            steps.remove(step);
        }
        self.often.retain(|(from, by, _)| from != node || by != step);
    }

    /// Adds what is known on another way that leads to the same line.
    pub fn meet(&mut self, other: &Heap) {
        for (mine, others) in self.vars.iter_mut().zip(&other.vars) {
            mine.extend(others.iter().cloned());
        }
        for (mine, others) in self.sources.iter_mut().zip(&other.sources) {
            mine.extend(others.iter().cloned());
        }
        self.caller.extend(other.caller.iter().cloned());
        for (site, nodes) in &other.results {
            self.results.entry(*site).or_default().extend(nodes.iter().cloned());
        }

        for (node, steps) in &other.inside {
            let mine = self.inside.entry(node.clone()).or_default();
            for (step, nodes) in steps {
                mine.entry(step.clone()).or_default().extend(nodes.iter().cloned());
            }
        }

        self.twice.extend(other.twice.iter().cloned());
        self.often.extend(other.often.iter().cloned());
        self.several.extend(other.several.iter().cloned());
        self.repeating.extend(other.repeating.iter().cloned());
    }
}
