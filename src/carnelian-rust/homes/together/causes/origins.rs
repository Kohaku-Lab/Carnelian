//! The error values reachable from exits, including causes and catches.

use std::collections::{BTreeMap, BTreeSet};

use crate::contracts::Use;
use crate::homes::{Uses, Want};
use crate::program::Exit;
use crate::source::Span;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step, Way};

/// Where an error came from in this function.
#[derive(Default)]
pub(super) struct Origins<'a> {
    pub exits: Vec<(Slot, Span)>,
    pub definitions: BTreeMap<Slot, &'a Line>,
    catches: BTreeMap<Slot, usize>,
    thrown: BTreeMap<usize, Vec<Slot>>,
    several: BTreeSet<Slot>,
    lines: Vec<&'a Line>,
}

impl<'a> Origins<'a> {
    /// The sources in the function itself, excluding nested closures.
    pub fn new(body: &'a Body) -> Result<Self, (Span, String)> {
        let mut found = Self::default();
        let mut pending = vec![body.lines.as_slice()];

        while let Some(lines) = pending.pop() {
            for line in lines {
                found.lines.push(line);
                match &line.step {
                    Step::Make { what: Make::Closure { .. }, .. } => continue,
                    Step::Scope { .. } => {
                        return Err((line.span, "a cleanup may add another error".into()))
                    }
                    _ => found.note(line),
                }

                pending.extend(line.step.below());
            }
        }
        Ok(found)
    }

    /// One definition or transfer to the caller or to a local handler.
    fn note(&mut self, line: &'a Line) {
        match &line.step {
            Step::Call { into: Some(slot), .. }
            | Step::Try { error: slot, .. }
            | Step::Name { into: slot, .. } => {
                if self.definitions.insert(*slot, line).is_some() {
                    self.several.insert(*slot);
                }
            }
            Step::Put { place, .. } if place.path.is_empty() => {
                self.several.insert(place.root);
            }

            Step::Catch { number, handlers, .. } => {
                for handler in handlers {
                    self.catches.insert(handler.into, *number);
                }
            }

            Step::Leave { to: Way::Failed(exit), with: Some(slot) } => match exit {
                Exit::Caller => self.exits.push((*slot, line.span)),
                Exit::Try(n) => self.thrown.entry(*n).or_default().push(*slot),
            },
            _ => {}
        }
    }

    /// The possible error records under a name and the causes they already contain.
    pub fn records(&self, root: Slot) -> BTreeSet<Slot> {
        let mut seen = BTreeSet::new();
        let mut pending = vec![root];
        while let Some(slot) = pending.pop() {
            if !seen.insert(slot) {
                continue;
            }
            if let Some(from) = self.predecessors(slot) {
                pending.extend(from);
            }

            if let Some(line) = self.definitions.get(&slot) {
                if let Step::Call { does: Does::Because, args, .. } = &line.step {
                    pending.extend(args);
                }
            }
        }
        seen
    }

    /// No write or retention through an alias can invalidate a producer's field proof.
    pub fn independent(&self, body: &Body, mut errors: BTreeSet<Slot>) -> Result<(), String> {
        let mut aliases = BTreeMap::<Slot, Vec<Slot>>::new();
        let mut other = Vec::new();
        for &line in &self.lines {
            match &line.step {
                Step::Leave { to: Way::Failed(_), .. } => {}
                Step::Name { into, place } => aliases.entry(place.root).or_default().push(*into),

                Step::Call {
                    does: Does::Because | Does::HandsOver | Does::Holds,
                    args,
                    into: Some(to),
                } => {
                    for &arg in args {
                        aliases.entry(arg).or_default().push(*to);
                    }
                }
                _ => other.push(line),
            }
        }

        let mut todo: Vec<_> = errors.iter().copied().collect();
        while let Some(from) = todo.pop() {
            for &alias in aliases.get(&from).into_iter().flatten() {
                if errors.insert(alias) {
                    todo.push(alias);
                }
            }
        }

        for line in other {
            let usage = Uses::of(body, &line.step);
            for (slot, want) in usage.wants {
                if !errors.contains(&slot) || matches!(want, Want::Use(Use::Look)) {
                    continue;
                }

                let name = body.slots[slot].ty.key().unwrap_or("error");
                if let Step::Put { place, .. } = &line.step {
                    if let Some(Link::Field(field)) = place.path.first() {
                        return Err(format!(
                            "`{name}.{field}` was replaced and may still be held elsewhere"
                        ));
                    }
                }

                return Err(format!("another use of `{name}` may change or keep the error's data"));
            }
        }
        Ok(())
    }

    /// Follow a binding or the paths that can enter a handler with an error.
    pub fn predecessors(&self, slot: Slot) -> Option<&[Slot]> {
        if self.several.contains(&slot) {
            return Some(&[]);
        }
        if let Some(number) = self.catches.get(&slot) {
            return Some(self.thrown.get(number).map_or(&[], Vec::as_slice));
        }

        match &self.definitions.get(&slot)?.step {
            Step::Name { place, .. } if place.path.is_empty() => {
                Some(std::slice::from_ref(&place.root))
            }
            Step::Call { does: Does::Holds | Does::HandsOver, args, .. } => Some(args.as_slice()),
            _ => None,
        }
    }
}
