//! Objects that a variable has alone on each way to a line, and that are one object there.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::check::sharing::heap::node::Age;
use crate::check::sharing::heap::{Heap, Node, Nodes, Site, Step};
use crate::program::VarId;
use crate::source::Span;
use crate::types::Type;

/// An object that only one variable has, with everything in it that nothing else has.
struct Alone {
    root: Node,
    /// The steps from the root to each.
    paths: BTreeMap<Node, Vec<Step>>,
}

impl Heap {
    /// Gives one name to what a variable has alone here and on another way to the same line.
    pub fn unify(&mut self, other: &mut Heap) {
        for var in 0..self.vars.len().min(other.vars.len()) {
            if self.is_like(other, var) {
                continue;
            }
            let (Some(mine), Some(its)) = (self.alone(var), other.alone(var)) else {
                continue;
            };

            if let Some(both) = mine.root.met(&its.root) {
                self.call(&mine, &both);
                other.call(&its, &both);
            }
        }
    }

    /// The same where the loop at `span` begins again, for all `ways` that lead there. Until `renew`, the
    /// new names say that they are not as old as the turn that is over.
    pub fn keep(&mut self, ways: &mut [&mut Heap], span: Span) {
        for var in 0..self.vars.len() {
            // What was there before the loop, and stays, has a name already.
            let site = Site::of_turns(span, var);
            let is_named = self.vars[var].iter().any(|one| one.is_at(site));
            if !is_named && ways.iter().all(|way| self.is_like(way, var)) {
                continue;
            }

            let Some(mine) = self.alone(var) else {
                continue;
            };
            let all: Option<Vec<Alone>> = ways.iter().map(|way| way.alone(var)).collect();
            let is_one_type = |one: &Alone| one.root.ty() == mine.root.ty();
            let Some(all) = all.filter(|all| all.iter().all(is_one_type)) else {
                continue;
            };

            let kept = Node::kept(site, mine.root.ty().clone());
            self.call(&mine, &kept);
            for (way, its) in ways.iter_mut().zip(&all) {
                way.call(its, &kept);
            }
        }
    }

    /// Begins the new turn for what was kept.
    pub fn renew(&mut self) {
        self.rename(Node::renewed);
    }

    /// Whether a variable is the same on another way, and has the same in its fields.
    fn is_like(&self, other: &Heap, var: VarId) -> bool {
        if self.vars[var] != other.vars[var] {
            return false;
        }

        let mut seen: BTreeSet<&Node> = self.vars[var].iter().collect();
        let mut open: Vec<&Node> = seen.iter().copied().collect();
        while let Some(node) = open.pop() {
            let fields = |heap: &'_ Heap| -> Vec<Node> {
                let all = heap.children(node).filter(|(step, _)| matches!(step, Step::Field(_)));
                all.map(|(_, child)| child.clone()).collect()
            };
            if fields(self) != fields(other) {
                return false;
            }

            let below = self.children(node).filter(|(step, _)| matches!(step, Step::Field(_)));
            open.extend(below.map(|(_, child)| child).filter(|child| seen.insert(child)));
        }
        true
    }

    /// The object that a variable is for sure, when nothing else has it.
    fn alone(&self, var: VarId) -> Option<Alone> {
        let mine = self.vars.get(var)?;
        let root = mine.first().filter(|one| mine.len() == 1 && one.is_whole())?;
        if self.several.contains(root) || self.twice.contains(root) {
            return None;
        }

        // Most are in something else, and that is seen at once.
        let is_in = |(node, steps): (&Node, &BTreeMap<Step, Nodes>)| {
            node != root && steps.values().any(|children| children.contains(root))
        };
        if self.inside.iter().any(is_in) {
            return None;
        }

        let others = self.vars.iter().enumerate().filter(|(other, _)| *other != var);
        let others = others.map(|(_, nodes)| nodes).chain(&self.sources).chain([&self.caller]);
        let others = self.reach(&others.flatten().cloned().collect());
        if others.contains(root) {
            return None;
        }

        // A type that comes again has names of its own already, or there would be no end of them.
        let mut paths = BTreeMap::from([(root.clone(), Vec::new())]);
        let mut open = VecDeque::from([(root, Vec::new(), vec![root.ty()])]);
        while let Some((node, path, above)) = open.pop_front() {
            for (step, child) in self.children(node) {
                let is_ours = child.param().is_none() && !child.is_hidden();
                if !is_ours || others.contains(child) || above.contains(&child.ty()) {
                    continue;
                }

                if !paths.contains_key(child) {
                    let path: Vec<Step> = path.iter().chain([step]).cloned().collect();
                    let above = above.iter().copied().chain([child.ty()]).collect();
                    paths.insert(child.clone(), path.clone());
                    open.push_back((child, path, above));
                }
            }
        }
        Some(Alone { root: root.clone(), paths })
    }

    /// What is one step inside of a node, with the step.
    fn children(&self, node: &Node) -> impl Iterator<Item = (&Step, &Node)> {
        let steps = self.inside.get(node).into_iter().flatten();
        steps.flat_map(|(step, children)| children.iter().map(move |child| (step, child)))
    }

    /// Gives an object and what is in it the names that begin with `root`. What had such a name is one of
    /// those that were there before.
    fn call(&mut self, one: &Alone, root: &Node) {
        let mut names: BTreeMap<&Node, Node> = BTreeMap::new();
        let mut taken = Nodes::new();
        let mut several = Nodes::new();

        for (node, path) in &one.paths {
            let name = root.below(path, node.ty());
            let is_new = taken.insert(name.clone());
            if !is_new || !self.is_one(node) {
                several.insert(name.clone());
            }
            names.insert(node, name);
        }

        self.rename(|one| names.get(one).cloned().unwrap_or_else(|| one.unless_at(root)));
        self.several.extend(several);
    }
}

impl Site {
    /// The first `part` for objects that are one where two ways meet.
    const MET: usize = 1_000;
    /// The first `part` for what a variable has in each turn of a loop.
    const TURN: usize = 1_000_000;

    /// The site for what a variable has in each turn of the loop at `span`.
    fn of_turns(span: Span, var: VarId) -> Self {
        Self::new(span, Self::TURN + var)
    }

    /// Whether it is one of the sites for the turns of the loop at `span`.
    pub fn is_of_turns(&self, span: Span) -> bool {
        self.start == span.start && self.end == span.end && self.part >= Self::TURN
    }
}

impl Node {
    /// What a variable has when a turn of a loop is over.
    fn kept(site: Site, ty: Type) -> Node {
        Node::Made { site, path: Vec::new(), ty, age: Age::Kept }
    }

    /// The name for what stands at `path` inside of this one.
    fn below(&self, path: &[Step], ty: &Type) -> Node {
        let mut node = self.clone();
        if let Node::Made { path: own, ty: its, .. } = &mut node {
            (*own, *its) = (path.to_vec(), ty.clone());
        }
        node
    }

    /// Whether it was made in this turn, and is no part of something else.
    fn is_whole(&self) -> bool {
        matches!(self, Node::Made { path, age: Age::New, .. } if path.is_empty())
    }

    /// Whether it has the name for `at`.
    fn is_at(&self, at: Site) -> bool {
        matches!(self, Node::Made { site, .. } if *site == at)
    }

    /// The name for this one or `other`, whichever way was gone. They have to be of one type.
    fn met(&self, other: &Node) -> Option<Node> {
        let (Node::Made { site: mine, ty, .. }, Node::Made { site: its, ty: other, .. }) =
            (self, other)
        else {
            return None;
        };

        let mut site = *mine.max(its);
        if site.part < Site::MET {
            site.part += Site::MET;
        }
        (ty == other).then(|| Node::made(site, ty.clone()))
    }

    /// The same, or one from before when it has the name that `new` gets.
    fn unless_at(&self, new: &Node) -> Node {
        match (self.made_at(), new.made_at()) {
            (Some((mine, Age::New | Age::Kept)), Some((its, _))) if mine == its => {
                self.with_age(Age::Past)
            }
            _ => self.clone(),
        }
    }

    /// The same in the turn that begins, when it was kept.
    fn renewed(&self) -> Node {
        match self.made_at() {
            Some((_, Age::Kept)) => self.with_age(Age::New),
            _ => self.clone(),
        }
    }
}
