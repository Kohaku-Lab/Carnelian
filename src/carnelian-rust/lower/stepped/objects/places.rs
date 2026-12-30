//! New things, names for what is there, and new values for a place.

use crate::lower::forms::{Expr, Helper, StmtKind};
use crate::lower::names::{data_name, field_name};
use crate::lower::stepped::{is_shared, shared_as, Stepped};
use crate::program::{self, ConstRef, ExprKind};
use crate::steps::{Link, Make, Place, Slot};
use crate::types::Type;

impl<'s> Stepped<'s, '_> {
    /// Something new in a slot. Nothing happens when nobody looks at it.
    pub fn make(&mut self, into: Slot, what: &'s Make) -> StmtKind {
        if let Make::Closure { params, captures, body, .. } = what {
            return self.closure(into, params, captures, body);
        }

        if let Make::Object { class, fields } = what {
            let made = self.object(class, fields);
            return self.first(into, made, false);
        }
        let Some(kind) = self.kind_of(what) else {
            return StmtKind::Value(self.no_rust(&format!("{what:?}")));
        };
        let ty = self.body.slots[into].ty.clone();
        let value = program::Expr { kind, ty: ty.clone(), span: self.span };

        let made = match (what, &ty) {
            (Make::Nothing, Type::None) => Expr::Unit,
            _ => self.low.owned(&value),
        };
        let fresh = is_shared(&ty) && !matches!(what, Make::Const { .. });
        let made = if fresh { shared_as(&ty)(made) } else { made };
        self.first(into, made, true)
    }

    /// An object of a class in its `__init__`.
    fn object(&mut self, class: &str, fields: &[Slot]) -> Expr {
        let names = self.low.field_names.get(class).cloned().unwrap_or_default();
        let is_error = self.low.is_error(class);
        let fields: Vec<(String, Expr)> = names
            .iter()
            .zip(fields)
            .map(|(name, slot)| (field_name(name, is_error), self.kept(*slot)))
            .collect();

        if is_error {
            return Expr::Record { name: "Self".to_owned(), fields };
        }
        let name = data_name(&self.low.classes[class]);
        Expr::call("Self::from", Expr::Record { name, fields })
    }

    /// The value of the program that something new stands for.
    fn kind_of(&self, what: &Make) -> Option<ExprKind> {
        Some(match what {
            Make::Int(number) => ExprKind::Int(*number),
            Make::BigInt(digits, base) => ExprKind::BigInt(digits.clone(), *base),
            Make::Float(number) => ExprKind::Float(*number),
            Make::Bool(value) => ExprKind::Bool(*value),
            Make::Text(text) => ExprKind::Text(text.clone()),
            Make::Written(span) => ExprKind::Text(self.low.written_span(*span)),
            Make::Bytes(all) => ExprKind::Bytes(all.clone()),
            Make::Nothing => ExprKind::Nothing,

            Make::Const { of: None, name, lazy } => {
                ExprKind::Const(ConstRef { name: name.clone(), lazy: *lazy })
            }
            Make::Const { of: Some(of), name, lazy } => {
                ExprKind::ClassConst { of: of.clone(), name: name.clone(), lazy: *lazy }
            }

            Make::Some(one) => ExprKind::Some(Box::new(self.local(*one))),
            Make::Tuple(all) => ExprKind::Tuple(self.locals(all)),
            Make::List(all) => ExprKind::List(self.locals(all)),
            Make::Set(all) => ExprKind::Set(self.locals(all)),
            Make::Dict(all) => {
                let entry = |(key, value): &(Slot, Slot)| (self.local(*key), self.local(*value));
                ExprKind::Dict(all.iter().map(entry).collect())
            }

            Make::Variant { of, name, parts } => {
                ExprKind::Variant { of: of.clone(), name: name.clone(), args: self.locals(parts) }
            }
            Make::Object { .. } | Make::Closure { .. } => return None,
        })
    }

    /// A fresh pointer passes directly into its name. A named one stays with both names.
    fn assigned(&mut self, from: Slot) -> Expr {
        if self.slots.movable.contains(&self.slots.of(from)) || self.is_view(from) {
            Expr::Name(self.name(from))
        } else {
            self.kept(from)
        }
    }

    /// A name for what is at a place. One for all of a slot that never changes is no line at all.
    pub fn names(&mut self, into: Slot, place: &Place) -> Vec<StmtKind> {
        if place.path.is_empty() {
            if self.slots.of(into) == self.slots.of(place.root) {
                return Vec::new();
            }
            let value = self.assigned(place.root);
            return vec![self.first(into, value, false)];
        }

        let ty = self.body.slots[into].ty.clone();
        if self.body.slots[into].is_part {
            let made = self.part(place);
            return vec![self.first(into, made, false)];
        }

        let is_maybe = matches!(self.body.slots[place.root].ty, Type::Maybe(_));
        let made = match place.path.as_slice() {
            // Somebody else may have taken it away since the program asked.
            [Link::Known] if is_maybe => {
                let value = match &ty {
                    _ if self.is_view(place.root) => Expr::Name(self.name(place.root)),
                    Type::Rust(one) if one.borrows && !one.is_clone => {
                        Expr::Name(self.name(place.root)).method("as_ref", vec![])
                    }
                    _ => self.kept(place.root),
                };

                let args = vec![self.low.line(self.span)];
                let nothing = Box::new(self.low.help(Helper::Nothing, args));
                let otherwise = Expr::Closure { params: Vec::new(), value: nothing };
                value.method("unwrap_or_else", vec![otherwise])
            }

            [Link::Item(at)] if self.body.slots[into].is_view => {
                let of = Expr::Name(self.name(place.root));
                let at = Expr::Name(self.name(*at));
                let line = self.low.line(self.span);
                self.low.help(Helper::Item, vec![of, at, line])
            }
            _ => {
                let value = self.at(place, &ty);
                self.low.owned(&value)
            }
        };
        vec![self.first(into, made, false)]
    }

    /// A name for what stands right inside of a list or a dict.
    fn part(&mut self, place: &Place) -> Expr {
        let root = &self.body.slots[self.slots.of(place.root)];
        if root.is_view {
            let ty = self.body.slots[place.root].ty.clone();
            let ty = inside(&ty, &place.path[0]);
            let seen = self.at(place, ty.held());
            let seen = self.low.plain(&seen);
            return Expr::call("carnelian_std::own::Lent::new", seen);
        }

        let of = match root.is_lent {
            true => Expr::Name(self.name(place.root)).borrow(),
            false => Expr::Name(self.name(place.root)).method("clone", vec![]),
        };
        let line = self.low.stop_at(self.span).trim_end_matches(": ").to_owned();

        let (name, at) = match place.path.as_slice() {
            [Link::Item(at)] => ("Item", Expr::Name(self.name(*at))),
            [Link::Key(key)] => ("Entry", self.kept(*key)),
            [Link::Field(field)] => {
                let name = self.low.field_of(&self.local(place.root), field);
                let way = |sign: &str| Expr::Name(format!("|one| {sign}one.{name}"));
                let args = vec![of, Expr::Text(field.clone()), way("&"), way("&mut ")];
                let function = "carnelian_std::own::Field::new".to_owned();
                return Expr::Call { function, args };
            }
            _ => return self.no_rust("a name further in"),
        };

        let function = format!("carnelian_std::own::{name}::new");
        Expr::Call { function, args: vec![of, at, Expr::Text(line)] }
    }

    /// A place as a value of the program.
    fn at(&self, place: &Place, ty: &Type) -> program::Expr {
        let mut value = self.local(place.root);
        for (step, link) in place.path.iter().enumerate() {
            let of = Box::new(value.clone());
            let kind = match link {
                Link::Field(name) => ExprKind::Field { of, name: name.clone() },
                Link::Part(at) => ExprKind::Part { of, at: *at },
                Link::Item(at) => ExprKind::Index { of, at: Box::new(self.local(*at)) },
                Link::Key(key) => ExprKind::Entry { of, key: Box::new(self.local(*key)) },
                Link::Known => ExprKind::Known(of),
            };

            let is_last = step + 1 == place.path.len();
            let inner = if is_last { ty.clone() } else { inside(&value.ty, link) };
            value = program::Expr { kind, ty: inner, span: self.span };
        }
        value
    }

    /// Lets a place be what is in a slot.
    pub fn put(&mut self, place: &Place, from: Slot) -> StmtKind {
        let value = self.assigned(from);

        let Some(last) = place.path.last() else {
            let slot = self.slots.of(place.root);
            return match self.slots.begins_by_put(slot) {
                true => self.first(slot, value, false),
                false => StmtKind::Assign { place: Expr::Name(self.name(slot)), value },
            };
        };
        if place.path.len() > 1 {
            return StmtKind::Value(self.no_rust("a new value further in"));
        }

        self.put_in(place, last, value)
    }

    /// Lets one item, entry or field of something be this value.
    fn put_in(&mut self, place: &Place, last: &Link, value: Expr) -> StmtKind {
        // A field that is only a pointer or a number moves nothing.
        if matches!(last, Link::Field(_)) {
            self.low.plan.asks = None;
        }
        let of = self.changed(place.root);

        match last {
            Link::Item(at) => {
                let places = Expr::Array(vec![Expr::Name(self.name(*at))]).borrow();
                self.low.plan.asks = self.asks("items", vec![places]);
                let of = self.changed_there(place.root);
                let args = vec![of, Expr::Name(self.name(*at)), self.low.line(self.span)];
                let place = self.low.help(Helper::ItemMut, args).deref();
                StmtKind::Assign { place, value }
            }

            Link::Key(key) => {
                let looked = self.looked_at(*key);
                self.low.plan.asks = self.asks("key", vec![looked]);
                let of = self.changed(place.root);
                let key = self.kept(*key);
                StmtKind::Value(of.method("insert", vec![key, value]))
            }

            Link::Part(at) => {
                let place = Expr::Field { of: Box::new(of), name: at.to_string() };
                StmtKind::Assign { place, value }
            }
            Link::Field(field) => {
                let name = self.low.field_of(&self.local(place.root), field);
                let of = match self.low.is_own_field(&self.body.slots[place.root].ty, field) {
                    true => {
                        self.low.plan.asks = self.asks("field", vec![Expr::Text(field.clone())]);
                        self.low.asked(Expr::Name(self.name(place.root)))
                    }
                    false => of,
                };
                let place = Expr::Field { of: Box::new(of), name };
                StmtKind::Assign { place, value }
            }

            _ => StmtKind::Value(self.no_rust("a new value for a part")),
        }
    }

    /// A reference to what is in a slot.
    pub fn looked_at(&self, slot: Slot) -> Expr {
        let name = Expr::Name(self.name(slot));
        let kept = &self.body.slots[self.slots.of(slot)];
        match kept.given.is_some() && !kept.ty.is_plain() {
            true => name,
            false => name.borrow(),
        }
    }
}

/// The type of what is one step inside of something.
fn inside(ty: &Type, link: &Link) -> Type {
    match (ty, link) {
        (Type::Maybe(inner), Link::Known) => (**inner).clone(),
        (Type::Tuple(parts), Link::Part(at)) => parts[*at].clone(),
        (Type::List(item), Link::Item(_)) => (**item).clone(),
        (Type::Dict(_, value), Link::Key(_)) => (**value).clone(),
        _ => Type::None,
    }
}
