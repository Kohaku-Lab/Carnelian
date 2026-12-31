//! Places: a slot, and the way from there to a part of what is in it.

use crate::program::{Expr, ExprKind};
use crate::steps::writer::Writer;
use crate::steps::{Link, Place, Slot};

impl Writer {
    /// The place of a value. It is one step inside of a slot at most, so that no step looks into two things,
    /// and what is worked out later changes nothing on the way. The number or the key is in a slot, too.
    pub fn place(&mut self, value: &Expr) -> Place {
        let (of, link) = match &value.kind {
            ExprKind::Local(var) => return Place::of(self.itself(*var)),
            ExprKind::Lend(inner)
            | ExprKind::Give(inner)
            | ExprKind::View(inner)
            | ExprKind::Own(inner) => return self.place(inner),

            ExprKind::Known(of) if !value.is_kind_read() => (self.value(of), Link::Known),
            ExprKind::Field { of, name } => (self.value(of), Link::Field(name.clone())),
            ExprKind::Part { of, at } => (self.value(of), Link::Part(*at)),

            ExprKind::Index { of, at } => (self.value(of), Link::Item(self.fixed(at))),
            ExprKind::Entry { of, key } => (self.value(of), Link::Key(self.fixed(key))),
            _ => return Place::of(self.value(value)),
        };
        Place { root: of, path: vec![link] }
    }

    /// Notes that a slot is a part of something lent, if it is one.
    pub(crate) fn note_part(&mut self, into: Slot, place: &Place) {
        let root = &self.slots[place.root];
        let source = match place.path.as_slice() {
            [] => root.sequence_of,
            [Link::Field(_)] if root.ty.template_item().is_some() => Some(place.root),
            _ => None,
        };

        self.slots[into].sequence_of = source.or(self.slots[into].sequence_of);
        self.slots[into].is_part |= self.is_part(place);
        self.slots[into].is_view |= source.is_some() || self.is_lent(place);
    }

    /// A value that stays the same while the place is used, also when its variable gets another one.
    fn fixed(&mut self, value: &Expr) -> Slot {
        let from = self.value(value);
        if !self.slots[from].changes {
            return from;
        }

        let into = self.slot(value.ty.clone());
        self.name(into, from);
        into
    }
}
