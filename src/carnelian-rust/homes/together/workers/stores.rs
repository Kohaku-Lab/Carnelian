//! Values added to a result after construction, and the last use of each such value.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::{Gives, Use};
use crate::homes::together::workers::paths::{action, flat, scalar, Action, Paths};
use crate::homes::{operation, Graph, Uses};
use crate::program::Program;
use crate::steps::{Body, Line, Link, Slot, Step};

/// The only destination of a change, and the inputs it keeps.
pub(super) struct Change {
    pub target: Slot,
    pub kept: Vec<Slot>,
}

/// A change that neither publishes items elsewhere nor lends any of them to its caller.
fn change(body: &Body, step: &Step) -> Option<Change> {
    if let Step::Put { place, from } = step {
        let kept = match place.path.as_slice() {
            [Link::Key(key)] => vec![*key, *from],
            [Link::Item(_)] if scalar(&body.slots[*from].ty) => Vec::new(),
            _ => return None,
        };
        return Some(Change { target: place.root, kept });
    }

    let (Step::Call { does, args, into } | Step::Try { does, args, into, .. }) = step else {
        return None;
    };
    let row = operation(body, does, args, *into)?;
    let shared = row.shares && !args.first().is_some_and(|s| flat(&body.slots[*s].ty));
    if shared || !row.borrows.is_empty() || !matches!(row.gives, Gives::Nothing) {
        return None;
    }

    let mut target = None;
    let mut kept = Vec::new();
    for (at, &slot) in args.iter().enumerate() {
        match row.use_of(at) {
            Use::Change if target.is_none() => target = Some(slot),
            Use::Keep => kept.push(slot),
            Use::Look => {}
            Use::Change | Use::Take | Use::Reuse => return None,
        }
    }
    Some(Change { target: target?, kept })
}

/// The construction and consumption of objects, before choosing their representation.
pub(super) struct Stores<'a> {
    pub graph: Graph<'a>,
    pub paths: Paths,
    pub uses: Vec<Uses>,
    pub changes: BTreeMap<usize, Change>,
    pub definitions: BTreeMap<Slot, Vec<&'a Line>>,
    pub writes: BTreeMap<Slot, BTreeSet<usize>>,
}

impl<'a> Stores<'a> {
    /// The same slot numbering as the worker's original body.
    pub fn new(program: &Program, body: &'a Body) -> Self {
        let graph = Graph::new(body);
        let mut definitions = BTreeMap::<_, Vec<_>>::new();
        let mut changes = BTreeMap::new();
        let mut uses = Vec::new();
        for &line in &graph.lines {
            let usage = Uses::of(body, &line.step);
            for &(slot, _) in &usage.fills {
                definitions.entry(slot).or_default().push(line);
            }
            uses.push(usage);

            if let Some(write) = change(body, &line.step) {
                changes.insert(line.number, write);
            }
        }
        let paths = Paths::new(program, body, &definitions, &graph.lines);
        let mut stores = Self { graph, paths, uses, changes, definitions, writes: BTreeMap::new() };
        stores.destinations();
        stores
    }

    /// Each insertion belongs to every allocation its destination might reach.
    fn destinations(&mut self) {
        loop {
            let mut added = false;
            for (&at, change) in &self.changes {
                if change.kept.is_empty() {
                    continue;
                }
                for object in self.objects(change.target) {
                    added |= self.writes.entry(object).or_default().insert(at);
                }
            }

            if !added {
                break;
            }
        }
    }

    /// The objects that a path through an aggregate can stand for.
    fn objects(&self, slot: Slot) -> BTreeSet<Slot> {
        let mut work = vec![(slot, Vec::<Link>::new())];
        let mut objects = BTreeSet::new();
        let mut seen = BTreeSet::new();
        while let Some((next, mut links)) = work.pop() {
            let root = self.paths.birth(next);
            if !seen.insert((root, links.len())) || links.len() > self.paths.through.len() {
                continue;
            }

            if let Some((parent, link)) = self.paths.through.get(&root) {
                links.push(link.clone());
                work.push((*parent, links));
                continue;
            }

            match links.pop() {
                None => {
                    objects.insert(root);
                }
                Some(Link::Known) => work.push((root, links)),

                Some(Link::Part(at)) => {
                    let Some(&[line]) = self.definitions.get(&root).map(Vec::as_slice) else {
                        continue;
                    };
                    if let Action::Fresh(parts) = action(&line.step) {
                        if let Some(&part) = parts.get(at) {
                            work.push((part, links));
                        }
                    }
                }

                Some(Link::Item(_) | Link::Key(_)) => {
                    if let Some(&[line]) = self.definitions.get(&root).map(Vec::as_slice) {
                        if let Action::Fresh(parts) = action(&line.step) {
                            work.extend(parts.into_iter().map(|s| (s, links.clone())));
                        }
                    }

                    for at in self.writes.get(&root).into_iter().flatten() {
                        work.extend(self.changes[at].kept.iter().map(|&s| (s, links.clone())));
                    }
                }
                Some(Link::Field(_)) => {}
            }
        }
        objects
    }

    /// A name introduced by the transfer itself is a new route, not a use of an old one.
    fn old(&self, slot: Slot, origin: Slot, at: usize) -> bool {
        let mut current = slot;
        for _ in 0..=self.definitions.len() {
            if !self.paths.reaches(current, origin) {
                return false;
            }
            let Some(&[line]) = self.definitions.get(&current).map(Vec::as_slice) else {
                return true;
            };
            if line.number == at {
                return false;
            }

            if let Some(&from) =
                self.paths.roots.get(&current).or_else(|| self.paths.scratch.get(&current))
            {
                current = from;
            } else if let Some((from, _)) = self.paths.through.get(&current) {
                current = *from;
            } else {
                return true;
            }
        }
        true
    }

    /// The projections whose owners are read while the arguments are being evaluated.
    pub fn delayed(
        &self,
        body: &Body,
        projected: &BTreeMap<Slot, Option<usize>>,
    ) -> Result<BTreeSet<Slot>, &'a Line> {
        let mut delayed = BTreeSet::new();
        for (&at, change) in &self.changes {
            if !projected.contains_key(&change.target) {
                continue;
            }
            let mut owner = change.target;
            let mut start = at;
            let mut route = BTreeSet::new();

            while let Some(&(from, _)) = self.paths.through.get(&owner) {
                let [line] = self.definitions[&owner].as_slice() else {
                    return Err(self.graph.lines[at]);
                };
                if line.number >= start || !route.insert(owner) {
                    return Err(line);
                }
                start = line.number;
                owner = from;
            }

            for n in start + 1..at {
                let step = self.graph.lines[n];
                if self.uses[n].fills.iter().any(|(s, _)| route.contains(s)) {
                    continue;
                }
                for &(slot, _) in &self.uses[n].wants {
                    if !self.paths.reaches(slot, self.paths.birth(owner)) {
                        continue;
                    }

                    let reads = matches!(&step.step, Step::Name { into, .. } if scalar(&body.slots[*into].ty));
                    if self.changes.contains_key(&n) || route.contains(&slot) && !reads {
                        return Err(step);
                    }
                    delayed.insert(change.target);
                }
            }
        }
        Ok(delayed)
    }

    /// Can this same placement execute again before the allocation site does?
    pub fn repeats(&self, at: usize, slot: Slot) -> bool {
        let origin = self.paths.birth(slot);
        let mut seen = BTreeSet::new();
        let mut todo = self.graph.next[at].clone();
        while let Some(next) = todo.pop() {
            if next == at {
                return true;
            }
            if seen.insert(next) && !self.uses[next].fills.iter().any(|(item, _)| *item == origin) {
                todo.extend(&self.graph.next[next]);
            }
        }
        false
    }

    /// The first later use reachable without making a different object, even around a loop.
    pub fn later(&self, at: usize, slot: Slot) -> Option<&'a Line> {
        let origin = self.paths.birth(slot);
        let mut seen = BTreeSet::new();
        let mut todo = self.graph.next[at].clone();
        while let Some(next) = todo.pop() {
            if !seen.insert(next) {
                continue;
            }

            let usage = &self.uses[next];
            if usage.wants.iter().any(|(item, _)| self.old(*item, origin, at)) {
                return Some(self.graph.lines[next]);
            }
            if !usage.fills.iter().any(|(item, _)| *item == origin) {
                todo.extend(&self.graph.next[next]);
            }
        }
        None
    }
}
