//! The types written on variables whose representation is known.

use crate::form::plain::Plain;
use crate::homes::{Home, Layer};
use crate::layout;
use crate::steps::{Kind, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// A variable's type when it is not inferred from its guard, iterator or error.
    pub(in crate::form::plain) fn type_of(&self, slot: Slot) -> Option<String> {
        let kept = &self.body.slots[slot];
        if let Type::Function(signature) = &kept.ty {
            if self.jobs.threaded.contains(&slot) {
                return Some(layout::thread_callback(signature));
            }
        }

        if kept.kind == Kind::Value && self.sources.letters.contains(&slot) {
            return Some("char".to_owned());
        }

        let is_said = match (&kept.ty, self.homes.kinds[slot]) {
            _ if self.cells.contains_key(&slot) => false,
            _ if kept.kind != Kind::Value => false,
            (Type::Rust(_) | Type::None | Type::Broken, _) => false,
            (Type::Str | Type::Bytes, Home::View(_)) => true,
            (_, kind) => !matches!(kind, Home::View(Layer::Data) | Home::Change(_) | Home::Item),
        };
        is_said.then(|| layout::rust(&kept.ty, self.homes.kinds[slot]))
    }
}
