//! Places: a slot, and the way from there to a part of what is in it.

use crate::program::{Expr, ExprKind};
use crate::steps::writer::Writer;
use crate::steps::{Link, Place, Slot, Step};

impl Writer {
    /// The place of a value. Every number and every key on the way is in a slot, so that it stays the same
    /// when a variable in it changes.
    pub fn place(&mut self, value: &Expr) -> Place {
        let (of, link) = match &value.kind {
            ExprKind::Local(var) => return Place::of(*var),
            ExprKind::Lend(inner) | ExprKind::Give(inner) => return self.place(inner),

            ExprKind::Known(of) => (self.place(of), Link::Known),
            ExprKind::Field { of, name } => (self.place_near(of), Link::Field(name.clone())),
            ExprKind::Part { of, at } => (self.place(of), Link::Part(*at)),

            ExprKind::Index { of, at } => {
                let of = self.place_before(of, at);
                (of, Link::Item(self.fixed(at)))
            }
            ExprKind::Entry { of, key } => {
                let of = self.place_before(of, key);
                (of, Link::Key(self.fixed(key)))
            }
            _ => return Place::of(self.value(value)),
        };

        let Place { root, mut path } = of;
        path.push(link);
        Place { root, path }
    }

    /// The place of `of`. An object gets a slot of its own, so that no step looks into two of them.
    fn place_near(&mut self, of: &Expr) -> Place {
        self.place_unless(of, !of.ty.can_change())
    }

    /// The same where `inside` is worked out next. What that may change is looked up before.
    fn place_before(&mut self, of: &Expr, inside: &Expr) -> Place {
        self.place_unless(of, !of.ty.can_change() && !inside.may_act_or_stop())
    }

    /// The place of `of`, with a slot of its own unless it `stays` as it is.
    fn place_unless(&mut self, of: &Expr, stays: bool) -> Place {
        let place = self.place(of);
        if place.path.is_empty() || stays {
            return place;
        }

        let into = self.slot(of.ty.clone());
        self.push(Step::Name { into, place });
        Place::of(into)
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
