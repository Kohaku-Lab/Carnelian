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

            ExprKind::Known(of) => (self.value(of), Link::Known),
            ExprKind::Field { of, name } => (self.value(of), Link::Field(name.clone())),
            ExprKind::Part { of, at } => (self.value(of), Link::Part(*at)),

            ExprKind::Index { of, at } => (self.value(of), Link::Item(self.fixed(at))),
            ExprKind::Entry { of, key } => (self.value(of), Link::Key(self.fixed(key))),
            _ => return Place::of(self.value(value)),
        };
        Place { root: of, path: vec![link] }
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
