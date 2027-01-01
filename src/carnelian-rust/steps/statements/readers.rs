//! A shared read interval keeps the data in a single allocation until the last worker finishes.

use std::collections::BTreeMap;

use crate::program::Variable;
use crate::source::Span;
use crate::steps::writer::Writer;
use crate::steps::{Does, Kind, Slot, Step};
use crate::types::{Foreign, Type};

/// A data borrow used in the caller and the handle that can cross a thread boundary.
#[derive(Default)]
pub struct Sharing {
    starts: BTreeMap<usize, Vec<Slot>>,
    ends: BTreeMap<usize, Vec<Slot>>,
    owners: BTreeMap<Slot, Slot>,
    pub(crate) calls: Vec<(Span, String, String, Vec<usize>)>,
}

impl Sharing {
    /// Apply a proven calling convention to the same instruction in the final body.
    pub(crate) fn redirect(&self, step: &mut Step, span: Span) {
        if self.calls.is_empty() {
            return;
        }
        let (Step::Call { does, .. } | Step::Try { does, .. }) = step else { return };
        let Some(target) = does.name() else { return };

        for (site, original, name, views) in &self.calls {
            if span != *site || target != *original {
                continue;
            }

            *does = Does::Function {
                name: name.clone(),
                views: views.clone(),
                changes: does.changes().to_vec(),
                types: vec![],
                open: vec![],
            };
            break;
        }
    }

    /// Translate source positions once per body; no work for ordinary inputs.
    pub fn new(vars: &[Variable]) -> Self {
        let mut sharing = Self::default();
        for (slot, var) in vars.iter().enumerate() {
            for &(start, end, _) in &var.readers {
                sharing.starts.entry(start).or_default().push(slot);
                if let Some(last) = end {
                    sharing.ends.entry(last).or_default().push(slot);
                }
            }
        }
        sharing
    }
}

impl Writer {
    /// Convert the sole local owner at the first reader, not where the collection is made.
    pub(super) fn start_readers(&mut self) {
        let Some(slots) = self.shared.starts.remove(&self.span.start) else { return };
        for slot in slots {
            let data = self.slots[slot].ty.clone();
            let wrapper = Foreign {
                path: "std::sync::Arc".into(),
                args: vec![data.clone()],
                is_clone: false,
                ..Foreign::default()
            };

            let given = self.hands_over(slot);
            let arc = self.call(Does::SharedOwner, vec![given], Type::Rust(Box::new(wrapper)));
            let view = self.reader_view(arc, data);
            self.same.insert(slot, view);
            self.shared.owners.insert(view, arc);
        }
    }

    /// A pointer clone is enough for the lifetime of this worker.
    pub fn reader(&mut self, view: Slot) -> Option<Slot> {
        let &arc = self.shared.owners.get(&view)?;
        let owned = self.call(Does::AnotherReader, vec![arc], self.slots[arc].ty.clone());
        self.slots[owned].is_own = true;
        Some(owned)
    }

    /// A data view cannot outlive the handle in this environment.
    pub fn reader_view(&mut self, arc: Slot, ty: Type) -> Slot {
        let slot = self.call(Does::ReadShared, vec![arc], ty);
        self.slots[slot].kind = Kind::Reading;
        self.slots[slot].is_view = true;
        slot
    }

    /// Every handle that was sent has been dropped at the confirmed joins.
    pub(super) fn end_readers(&mut self) {
        let Some(slots) = self.shared.ends.remove(&self.span.start) else { return };
        for slot in slots {
            let Some(view) = self.same.remove(&slot) else { continue };
            let Some(arc) = self.shared.owners.remove(&view) else { continue };
            let data = self.call(Does::AfterReaders, vec![arc], self.slots[slot].ty.clone());
            self.slots[data].is_own = true;
            self.name(slot, data);
        }
    }
}
