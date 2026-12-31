//! How a thing goes on: looked at, changed, as one more pointer, as a copy, or itself.

use crate::contracts::Use;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, StmtKind};
use crate::homes::{is_behind, From, Held, Home, Layer, Uses, Want};
use crate::layout;
use crate::steps::{Kind, Line, Slot};
use crate::types::{is_of_project, Type};

/// Changes the representation of a present value without changing an absent one.
fn optional(value: Expr, body: Expr) -> Expr {
    let convert = Expr::Closure { params: vec!["one".into()], value: Box::new(body) };
    value.method("map", vec![convert])
}

impl Plain<'_> {
    /// What a step gets for the slot that it uses at the place `at`.
    pub fn given(&mut self, line: &Line, at: usize) -> Expr {
        let want = Uses::of(self.body, &line.step).wants[at].1;
        self.given_as(line, at, want)
    }

    /// The same for somebody who already knows what the step wants there.
    pub fn given_as(&mut self, line: &Line, at: usize, want: Want) -> Expr {
        let (slot, held) = self.homes.held[line.number][at];
        if self.fresh.contains(&slot) {
            return Expr::call("carnelian_std::own::Cell::from_data", self.name(slot));
        }

        match want {
            Want::Name(into) => self.named(into, slot, held),
            Want::Use(Use::Take) => self.itself(slot, held),
            _ => match held {
                Held::Borrow => self.looked_at(slot),
                Held::BorrowMut => self.changed(slot),
                Held::Lend => self.place_of(slot),
                Held::Point | Held::Copy => self.another(slot),
                Held::Move | Held::TakeOut => self.stored(slot),
            },
        }
    }

    /// A reference to what a slot has, or a small value itself.
    pub fn looked_at(&mut self, slot: Slot) -> Expr {
        let (ty, kind) = (&self.body.slots[slot].ty, self.homes.kinds[slot]);
        let name = self.name(slot);
        if kind == Home::Value && ty.is_plain() {
            return name;
        }

        match (ty, kind) {
            (Type::Any(..), Home::View(Layer::Pointer)) => name.deref().deref().borrow(),
            (Type::Any(..), Home::Shared) => name.deref().borrow(),
            _ if !self.is_behind(slot) => match kind {
                Home::Change(_) if matches!(ty, Type::List(_)) => name.deref().borrow(),
                Home::View(_) | Home::Change(_) => name,
                _ => name.borrow(),
            },
            _ => self.inside(slot).deref().borrow(),
        }
    }

    /// What a slot has, to call its methods or to name its parts.
    pub fn inside(&mut self, slot: Slot) -> Expr {
        let name = self.name(slot);
        if let Some((_, open)) = self.open.iter().rev().find(|(one, _)| *one == slot) {
            return Expr::name(open);
        }
        match self.is_behind(slot) {
            true => name.method(self.reading(slot), vec![]),
            false => name,
        }
    }

    /// The same to change it.
    pub fn inside_changed(&mut self, slot: Slot) -> Expr {
        let name = self.name(slot);
        match self.is_behind(slot) {
            true if self.cells.contains_key(&slot) => name.method("write_cell", vec![]),
            true => name.method("borrow_mut", vec![]),
            false => name,
        }
    }

    /// A reference through which what a slot has can change.
    pub fn changed(&mut self, slot: Slot) -> Expr {
        let of = if self.open.iter().any(|(i, _)| *i == slot) {
            self.inside(slot)
        } else {
            self.inside_changed(slot)
        };
        let is_borrowed = matches!(self.homes.kinds[slot], Home::Change(_) | Home::View(_));
        let place = if self.is_behind(slot) || is_borrowed { of.deref() } else { of };
        Expr::BorrowMut(Box::new(place))
    }

    /// Whether a slot is a borrow of what stands right in an enum.
    pub(super) fn is_in_enum(&self, slot: Slot) -> bool {
        self.homes.in_enums[slot] && self.homes.kinds[slot] == Home::View(Layer::Data)
    }

    /// Where something is, for a function that takes a place.
    pub(super) fn place_of(&mut self, slot: Slot) -> Expr {
        if !self.is_in_enum(slot) {
            return self.lent(slot);
        }
        Expr::call("carnelian_std::own::Lent::new", self.name(slot)).borrow()
    }

    /// The pointer, for somebody who may want one of his own.
    pub fn lent(&mut self, slot: Slot) -> Expr {
        let name = self.name(slot);
        if let Some(&edit) = self.cells.get(&slot) {
            return name.method(if edit { "edit" } else { "see" }, vec![]).borrow();
        }
        match self.homes.kinds[slot] {
            Home::View(_) | Home::Change(_) => name,
            Home::Value if self.body.slots[slot].ty.is_plain() => name,
            _ => name.borrow(),
        }
    }

    /// One more pointer to the same thing, or a copy of what never changes.
    pub fn another(&mut self, slot: Slot) -> Expr {
        let name = self.name(slot);
        let is_borrowed = matches!(self.homes.kinds[slot], Home::View(_) | Home::Change(_));
        if matches!(self.body.slots[slot].kind, Kind::Error(_)) {
            return name.method("clone", vec![]);
        }

        match &self.body.slots[slot].ty {
            ty if ty.is_plain() => name,
            // One more reference is as good as this one.
            _ if self.anywhere[slot] => name,
            ty => {
                self.note_kept(slot);
                name.method(copying(ty, is_borrowed), vec![])
            }
        }
    }

    /// A slot that nobody uses any more, as things are kept: an object is behind a pointer.
    fn stored(&mut self, slot: Slot) -> Expr {
        let name = self.name(slot);
        match self.homes.kinds[slot] {
            Home::Own => self.shared_option(&self.body.slots[slot].ty, name),
            _ => name,
        }
    }

    /// The thing itself, for somebody who has it alone from now on.
    fn itself(&mut self, slot: Slot, held: Held) -> Expr {
        let ty = &self.body.slots[slot].ty;
        let name = self.name(slot);
        if held != Held::TakeOut {
            return if held == Held::Copy { self.another(slot) } else { name };
        }

        if let Type::Maybe(inner) = ty {
            let value = self.taken(inner, Expr::name("one"));
            return optional(name, value);
        }
        self.taken(ty, name)
    }

    /// A slot under another name.
    fn named(&mut self, into: Slot, slot: Slot, held: Held) -> Expr {
        let name = self.name(slot);
        let is_borrowed = matches!(self.homes.kinds[slot], Home::View(_) | Home::Change(_));

        match held {
            Held::Borrow if self.homes.kinds[slot] == Home::Change(Layer::Data) => {
                name.deref().borrow()
            }
            Held::Borrow if is_borrowed => name,
            Held::Borrow => self.as_view(into, name),
            Held::BorrowMut => Expr::BorrowMut(Box::new(name.deref())),
            Held::Point | Held::Copy => self.another(slot),
            _ if self.homes.kinds[into] == Home::Shared => self.stored(slot),
            _ => name,
        }
    }

    /// A value that a step gives, as the slot has it that gets it.
    pub fn kept(&mut self, into: Slot, value: Expr) -> Expr {
        let ty = &self.body.slots[into].ty;
        match &self.comes {
            From::New if self.homes.kinds[into] == Home::Shared => self.behind(ty, value),
            From::Inside(_) | From::Same(_) => self.part(into, value),
            _ => value,
        }
    }

    /// Something that a step gives a reference to, as the slot has it that gets it.
    pub fn part(&mut self, into: Slot, found: Expr) -> Expr {
        let ty = &self.body.slots[into].ty;

        match self.homes.kinds[into] {
            Home::View(_) | Home::Change(_) => found,
            _ if ty.is_plain() => found.deref(),
            _ => {
                self.note_part(into);
                let copy = found.method(copying(ty, true), vec![]);
                match self.homes.in_enums[into] {
                    true => self.shared_option(ty, copy),
                    false => copy,
                }
            }
        }
    }

    /// What stands at a place, as the slot has it that gets it.
    pub fn at_place(&mut self, into: Slot, place: Expr) -> Expr {
        match self.homes.kinds[into] {
            Home::View(_) => self.as_view(into, place),
            _ if self.body.slots[into].ty.is_plain() => place,
            _ => {
                self.note_part(into);
                place.method("clone", vec![])
            }
        }
    }

    /// A reference to a place, in the form in which a view of this type is.
    fn as_view(&self, into: Slot, place: Expr) -> Expr {
        match (&self.body.slots[into].ty, self.homes.kinds[into]) {
            (Type::Str, Home::View(Layer::Data)) => place.method("as_str", vec![]),
            (Type::Bytes, Home::View(Layer::Data)) => place.method("as_slice", vec![]),
            _ => place.borrow(),
        }
    }

    /// The first pointer to owned data, inside the option when there is one.
    pub(super) fn shared_option(&self, ty: &Type, value: Expr) -> Expr {
        if let Type::Maybe(inner) = ty {
            if is_behind(inner) {
                return optional(value, self.behind(inner, Expr::name("one")));
            }
        }
        self.behind(ty, value)
    }

    /// Something new behind its first pointer.
    pub fn behind(&self, ty: &Type, value: Expr) -> Expr {
        if !is_behind(ty) {
            return value;
        }

        if ty.has_own_parts() {
            return Expr::call("crn::own::shared", value);
        }
        if matches!(ty, Type::Class(name, _) if !is_of_project(name) && name.path != Type::TEMPLATE)
        {
            let head = layout::rust(ty, Home::Shared);
            let head = head.split_once('<').map_or(head.as_str(), |(name, _)| name).to_owned();
            return Expr::call(&format!("{head}::from"), value);
        }

        let around = layout::share("{}");
        let (before, behind) = around.split_once("{}").unwrap_or((&around, ""));
        Expr::Written(vec![Ok(before.to_owned()), Err(value), Ok(behind.to_owned())])
    }

    /// Whether what a slot has is behind a pointer that has to be opened.
    pub(super) fn is_behind(&self, slot: Slot) -> bool {
        let ty = &self.body.slots[slot].ty;
        let is_pointer = matches!(
            self.homes.kinds[slot],
            Home::Shared | Home::Item | Home::View(Layer::Pointer) | Home::Change(Layer::Pointer)
        );
        is_pointer
            && (is_behind(ty)
                || self.homes.kinds[slot] == Home::Item && matches!(ty, Type::Maybe(_)))
            && (self.homes.kinds[slot] != Home::Item || !self.sources.direct(slot))
    }

    /// Opens a thing for some lines, so that names can lead into it.
    pub fn opens(&mut self, slot: Slot, mutable: bool) -> StmtKind {
        let method = if mutable { "borrow_mut" } else { self.reading(slot) };
        let value = self.name(slot).method(method, vec![]);
        let name = self.names.opened(slot);
        self.open.push((slot, name.clone()));
        StmtKind::Let { mutable, name, ty: None, value: Some(value) }
    }

    /// Closes it again. The end of a block does that by itself.
    pub fn closes(&mut self, slot: Slot, is_end: bool) -> Option<StmtKind> {
        let at = self.open.iter().rposition(|(one, _)| *one == slot)?;
        let (_, name) = self.open.remove(at);
        (!is_end).then(|| StmtKind::Value(Expr::call("drop", Expr::Name(name))))
    }
}

/// The method that gives another value of a type, of a reference to one or of a value itself.
fn copying(ty: &Type, is_borrowed: bool) -> &'static str {
    match ty {
        Type::Str if is_borrowed => "to_owned",
        Type::Bytes if is_borrowed => "to_vec",
        _ => "clone",
    }
}
