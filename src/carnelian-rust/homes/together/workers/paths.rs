//! The allocation a name reaches, and the paths that give access to its contents.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::{Gives, Runs, Use};
use crate::homes::operation;
use crate::program::{Packed, Program};
use crate::source::Span;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step, Way};
use crate::types::Type;

/// The expression that prevents a handoff, with the reason and a way to avoid it.
pub(super) struct Conflict {
    pub span: Span,
    pub reason: String,
    pub repair: &'static str,
}

/// The parts of a result and the paths used to fill them.
#[derive(Default)]
pub(super) struct Members {
    pub owned: BTreeSet<Slot>,
    pub projected: BTreeMap<Slot, Option<usize>>,
    pub late: BTreeSet<Slot>,
}

impl Members {
    /// Owned slots and borrowed positions, in the representation the worker uses.
    pub fn pack(
        &self,
        body: &Body,
        data: impl Fn(&Type) -> Option<Type>,
    ) -> Option<BTreeMap<Slot, Packed>> {
        let mut parts = BTreeMap::new();
        for &slot in &self.owned {
            let ty = data(&body.slots[slot].ty)?;
            parts.insert(slot, Packed { ty, projected: false, position: None, late: false });
        }

        for (&slot, &position) in &self.projected {
            let ty = data(&body.slots[slot].ty)?;
            let late = self.late.contains(&slot);
            parts.insert(slot, Packed { ty, projected: true, position, late });
        }
        Some(parts)
    }
}

/// The ways back to the caller, excluding the returns of other functions.
pub(super) fn exits(lines: &[Line]) -> Vec<(Slot, Span)> {
    let mut todo = vec![lines];
    let mut values = Vec::new();

    while let Some(block) = todo.pop() {
        for line in block {
            if let Step::Leave { to: Way::Caller, with: Some(slot) } = line.step {
                values.push((slot, line.span));
            }
            if !matches!(line.step, Step::Make { what: Make::Closure { .. }, .. }) {
                todo.extend(line.step.below());
            }
        }
    }
    values
}

/// Values with no path to an object that could be kept elsewhere.
pub(super) fn scalar(ty: &Type) -> bool {
    match ty.bare() {
        Type::Tuple(parts) => parts.iter().all(scalar),
        Type::Maybe(item) => scalar(item),
        other => matches!(
            other.widened(),
            Type::Int | Type::BigInt | Type::Float | Type::Str | Type::Bool | Type::Bytes
        ),
    }
}

/// A collection whose contents carry no identity across an operation.
pub(super) fn flat(ty: &Type) -> bool {
    match ty.bare() {
        Type::List(item) | Type::Set(item) => scalar(item),
        Type::Dict(key, value) => scalar(key) && scalar(value),
        _ => false,
    }
}

/// An observation that cannot invoke a method on a packed record.
pub(super) fn observes(ty: &Type, runs: &[Runs]) -> bool {
    if flat(ty) || ty.is_container() && runs.is_empty() {
        return true;
    }
    matches!(ty.bare(), Type::Dict(key, _) if scalar(key)) && runs == [Runs::Equals, Runs::Hashes]
}

/// A new container sharing only values is independent of its sources.
pub(super) fn independent_items(body: &Body, step: &Step) -> bool {
    let Step::Call { does, args, into: Some(into) } = step else { return false };
    if !flat(&body.slots[*into].ty) {
        return false;
    }

    let Some(row) = operation(body, does, args, Some(*into)) else { return false };
    row.gives == Gives::Shared
        && row.borrows.is_empty()
        && row.uses.iter().all(|how| *how == Use::Look)
}

/// The part that a step plays in a tree of returned objects.
#[derive(Clone, Debug)]
pub(super) enum Action {
    Fresh(Vec<Slot>),
    Forward(Slot),
    Project(Slot, Link),
    Exchange(Slot, Slot),
    Operation,
    Return,
    Unknown,
}

/// Where a newly made value gets its parts. Constants are not new objects.
fn made(what: &Make) -> Action {
    match what {
        Make::Some(slot) => Action::Forward(*slot),
        Make::Tuple(_) | Make::List(_) | Make::Set(_) | Make::Dict(_) | Make::Nothing => {
            Action::Fresh(what.parts())
        }

        Make::Int(_)
        | Make::Limit(_)
        | Make::BigInt(..)
        | Make::Float(_)
        | Make::Bool(_)
        | Make::Text(_)
        | Make::Written(_)
        | Make::Bytes(_) => Action::Unknown,

        Make::Failed
        | Make::Exception
        | Make::Const { .. }
        | Make::Fixed(_)
        | Make::Object { .. }
        | Make::Variant { .. }
        | Make::Closure { .. } => Action::Unknown,
    }
}

/// A step with an unknown destination cannot be evidence of an exclusive handoff.
pub(super) fn action(step: &Step) -> Action {
    match step {
        Step::Make { what, .. } => made(what),
        Step::Name { place, .. } => match place.path.as_slice() {
            [] => Action::Forward(place.root),
            [link] => Action::Project(place.root, link.clone()),
            [_, _, ..] => Action::Unknown,
        },
        Step::Put { place, from } if place.path.is_empty() => Action::Forward(*from),
        Step::Put { .. } => Action::Operation,

        Step::Call { does: Does::New { .. }, args, .. } => Action::Fresh(args.clone()),
        Step::Call { does: Does::MovesAll, args, .. } if args.len() == 2 => {
            Action::Exchange(args[0], args[1])
        }
        Step::Call { .. } | Step::Try { .. } => Action::Operation,
        Step::Leave { to: Way::Caller, .. } => Action::Return,

        Step::Leave { .. }
        | Step::Suspend(_)
        | Step::Begin
        | Step::Together(_)
        | Step::Batch { .. }
        | Step::Choose { .. }
        | Step::Open { .. }
        | Step::Loop { .. }
        | Step::Scope { .. }
        | Step::Catch { .. }
        | Step::Rust(_) => Action::Unknown,
    }
}

/// A storage route is based on an allocation, not the temporary holding it at this step.
#[derive(Default)]
pub(super) struct Paths {
    pub roots: BTreeMap<Slot, Slot>,
    pub through: BTreeMap<Slot, (Slot, Link)>,
    pub scratch: BTreeMap<Slot, Slot>,
    pub fields: BTreeMap<Slot, usize>,
}

impl Paths {
    /// The original names and positional projections of every single-definition slot.
    pub fn new(
        program: &Program,
        body: &Body,
        definitions: &BTreeMap<Slot, Vec<&Line>>,
        lines: &[&Line],
    ) -> Self {
        let mut paths = Self::default();
        for (&slot, defs) in definitions {
            let [line] = defs.as_slice() else { continue };
            match action(&line.step) {
                Action::Forward(from) => {
                    paths.roots.insert(slot, from);
                }
                Action::Project(from, link) => {
                    paths.projection(program, body, slot, from, link);
                }

                Action::Fresh(_)
                | Action::Operation
                | Action::Exchange(..)
                | Action::Return
                | Action::Unknown => {}
            }
        }

        for line in lines {
            if let Step::Call { does: Does::MovesAll, args, .. } = &line.step {
                let (from, into) = (paths.birth(args[0]), paths.birth(args[1]));
                if from != into {
                    paths.scratch.insert(into, args[0]);
                }
            }
        }
        paths
    }

    /// A field is the corresponding position in the constructor and in the worker tuple.
    fn projection(&mut self, program: &Program, body: &Body, slot: Slot, from: Slot, link: Link) {
        if let (Link::Field(field), Type::Class(name, _)) = (&link, body.slots[from].ty.bare()) {
            let mut classes = program.classes.iter().chain(&program.others);
            let class = classes.find(|c| c.name.path == name.path);
            if let Some(at) = class.and_then(|c| c.fields.iter().position(|f| f.name == *field)) {
                self.fields.insert(slot, at);
                self.through.insert(slot, (from, Link::Part(at)));
                return;
            }
        }
        self.through.insert(slot, (from, link));
    }

    /// The slot filled at the allocation site. Moving an entire list for sorting preserves it.
    pub fn birth(&self, mut slot: Slot) -> Slot {
        for _ in 0..self.roots.len() + self.scratch.len() {
            let Some(from) = self.roots.get(&slot).or_else(|| self.scratch.get(&slot)) else {
                break;
            };
            slot = *from;
        }
        slot
    }

    /// The aliases of an allocation on the path to a caller or an enclosing object.
    pub fn chain(&self, mut slot: Slot) -> Option<Vec<Slot>> {
        let mut path = vec![slot];
        while let Some(&from) = self.roots.get(&slot) {
            if path.len() > self.roots.len() {
                return None;
            }
            path.push(from);
            slot = from;
        }
        Some(path)
    }

    /// All existing paths into the object before it is handed to a new owner.
    pub fn reaches(&self, mut slot: Slot, object: Slot) -> bool {
        for _ in 0..=self.through.len() {
            let root = self.birth(slot);
            if root == object {
                return true;
            }
            let Some((from, _)) = self.through.get(&root) else { return false };
            slot = *from;
        }
        true
    }

    /// Paths borrowed from a result can be used for local observations and updates only.
    pub fn borrows(&self, members: &BTreeSet<Slot>) -> BTreeSet<Slot> {
        let mut known = members.clone();
        loop {
            let before = known.len();
            for (&into, (from, _)) in &self.through {
                if known.contains(from) {
                    known.insert(into);
                }
            }
            if known.len() == before {
                break;
            }
        }

        known.retain(|slot| self.through.contains_key(slot));
        known
    }
}
