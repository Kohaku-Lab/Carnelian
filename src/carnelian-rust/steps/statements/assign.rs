//! Lines that give something a value.

use crate::program::{Expr, ExprKind, Made, Slot as Names, StmtKind};
use crate::steps::values::Got;
use crate::steps::writer::Writer;
use crate::steps::{Does, Link, Make, Place, Slot, Step};
use crate::types::Type;

impl Writer {
    /// A line that gives something another value. That is worked out before the place.
    pub fn assigns(&mut self, line: &StmtKind) {
        match line {
            StmtKind::Set { var, .. } if self.direct.contains(var) => {}
            StmtKind::Set { var, value, is_first: true } if self.is_same(*var, value) => {}
            StmtKind::Set { var, value, is_first } => {
                let from = self.definition(*var, value);
                match is_first {
                    true => self.name(*var, from),
                    false => self.put(*var, from),
                }
            }

            StmtKind::Unpack { slot, value } => {
                let from = self.value(value);
                self.bind(slot, Got::One(from));
            }

            StmtKind::Put { place, value } => {
                let from = self.value(value);
                self.puts(place, from);
            }

            StmtKind::Update { place, old, made } => self.updates(place, *old, made),
            StmtKind::Swap { of, first, second } => self.swaps(of, first, second),
            StmtKind::Delete(place) => self.deletes(place),
            _ => {
                self.misses("this line");
            }
        }
    }

    /// Lets a place be what is in a slot.
    fn puts(&mut self, place: &Expr, from: Slot) {
        if let ExprKind::Slice { of, from: first, to, step } = &place.kind {
            let ends = [first, to, step];
            let mut args = vec![self.value(of), from];
            args.extend(ends.into_iter().flatten().map(|end| self.value(end)));
            let does = Does::PutSlice { has: ends.map(Option::is_some) };
            return self.push(Step::Call { into: None, does, args });
        }

        if !place.is_place() {
            self.misses("a new value for this");
            return;
        }

        let place = self.place(place);
        self.push(Step::Put { place, from });
    }

    /// `place op= value`. The way to the place is gone once, before the value is worked out.
    fn updates(&mut self, place: &Expr, old: Slot, made: &Made) {
        let (target, is_known) = match &place.kind {
            ExprKind::Known(inner) => (&**inner, true),
            _ => (place, false),
        };
        let at = self.place(target);

        // A part of something gets the name, and a variable has it already.
        let mut there = at.root;
        if !at.path.is_empty() {
            there = if is_known { self.slot(target.ty.clone()) } else { old };
            self.push(Step::Name { into: there, place: at.clone() });
        }
        if is_known {
            let known = Place { root: there, path: vec![Link::Known] };
            self.push(Step::Name { into: old, place: known });
        }

        match made {
            Made::Another(value) => there = self.value(value),
            Made::InPlace(call) => self.done(call),
            Made::Repeated(count) => {
                let args = vec![old, self.value(count)];
                let all = self.call(Does::Repeat, args, place.ty.clone());
                let does = Does::PutSlice { has: [false; 3] };
                self.push(Step::Call { into: None, does, args: vec![old, all] });
            }
        }

        // What changed where it is goes back only if something else may be there by now. One that stands
        // right in its place cannot leave it while it has a name.
        let stands = target.part_of().is_some_and(|of| of.ty.has_own_parts());
        let is_there = match made {
            Made::InPlace(_) | Made::Repeated(_) if stands => true,
            Made::Another(_) => false,
            Made::InPlace(call) => !call.children().into_iter().any(Expr::does_something),
            Made::Repeated(count) => !count.does_something(),
        };

        if !is_there && !at.path.is_empty() {
            self.push(Step::Put { place: at, from: there });
        }
    }

    /// `xs[a], xs[b] = xs[b], xs[a]`, where each number is worked out each time that it stands there.
    fn swaps(&mut self, of: &Expr, first: &Expr, second: &Expr) {
        // What stands right in the list has no pointer that could be kept meanwhile.
        let lent = self.cells && matches!(of.kind, ExprKind::Local(i) if self.slots[i].is_view);
        if of.ty.has_own_parts() || lent {
            let args = [of, second, first].map(|one| self.value(one)).to_vec();
            return self.push(Step::Call { into: None, does: Does::Swap, args });
        }

        let ty = match &of.ty {
            Type::List(item) => (**item).clone(),
            _ => Type::None,
        };
        let item = |at: &Expr| {
            let kind = ExprKind::Index { of: Box::new(of.clone()), at: Box::new(at.clone()) };
            Expr { kind, ty: ty.clone(), span: at.span }
        };

        let (one, other) = (item(first), item(second));
        let (from_other, from_one) = (self.value(&other), self.value(&one));
        self.puts(&one, from_other);
        self.puts(&other, from_one);
    }

    /// `del entries[key]`.
    fn deletes(&mut self, place: &Expr) {
        if let ExprKind::Slice { of, from, to, step } = &place.kind {
            let ends = [from, to, step];
            let mut args = vec![self.value(of)];
            args.extend(ends.into_iter().flatten().map(|end| self.value(end)));
            let does = Does::DeleteSlice { has: ends.map(Option::is_some) };
            return self.push(Step::Call { into: None, does, args });
        }

        let ty = place.part_of().map_or(Type::None, |of| of.ty.clone());
        let Place { root, mut path } = self.place(place);
        let Some(Link::Key(key) | Link::Item(key)) = path.pop() else {
            self.misses("this `del`");
            return;
        };

        let of = self.slot(ty);
        self.push(Step::Name { into: of, place: Place { root, path } });
        self.push(Step::Call { into: None, does: Does::Delete, args: vec![of, key] });
    }

    /// Gives names to an item or to its parts.
    pub fn bind(&mut self, names: &Names, got: Got) {
        match (names, got) {
            (Names::One(var), got) => {
                let from = self.whole(got);
                self.name(*var, from);
            }
            (Names::Several(names), got) => self.bind_parts(names, got),
            (Names::List(names, _), got) => self.bind_list(names, got),
        }
    }

    /// Gives a name to each part of an item.
    pub fn bind_parts(&mut self, names: &[Names], got: Got) {
        let from = match got {
            Got::One(from) => from,
            Got::Several(parts) if parts.len() == names.len() => {
                return names.iter().zip(parts).for_each(|(one, got)| self.bind(one, got));
            }
            Got::Several(_) => {
                self.misses("these names for an item");
                return;
            }
        };

        let Type::Tuple(types) = self.slots[from].ty.clone() else {
            self.misses("the parts of this");
            return;
        };
        if types.len() != names.len() {
            self.misses("these names for the parts");
        }

        let endpoints =
            |ty: &Type| matches!(ty, Type::Rust(value) if !value.borrows && !value.is_copy);
        let received = types.iter().any(endpoints) && self.received_tuple(from);
        let unpack = received && self.slots[from].name.is_none();

        if unpack {
            let stored = types.iter().cloned().map(|ty| {
                if endpoints(&ty) {
                    Type::Own(Box::new(ty))
                } else {
                    ty
                }
            });
            self.slots[from].ty = Type::Tuple(stored.collect());
        }

        let from = if received && !unpack { self.hands_over(from) } else { from };
        for (at, (one, ty)) in names.iter().zip(types).enumerate() {
            let take = received && endpoints(&ty);
            let part = self.part(from, Link::Part(at), ty);
            if take && self.endpoint(one, part) {
                continue;
            }
            self.bind(one, Got::One(part));
        }
    }

    /// A discarded endpoint is released now; a noncopyable owner keeps the part itself.
    fn endpoint(&mut self, name: &Names, part: Slot) -> bool {
        self.slots[part].is_own = true;
        let Names::One(into) = name else { return false };
        if self.slots[*into].name.as_deref() == Some("_") {
            self.push(Step::Call { into: None, does: Does::HandsOver, args: vec![part] });
            return true;
        }

        if self.slots[part].ty.foreign().is_some_and(|ty| !ty.is_clone) {
            self.slots[*into].is_own = true;
        }
        false
    }

    /// A result of a crate, through any plain local names leading to the tuple.
    fn received_tuple(&self, mut source: Slot) -> bool {
        for line in self.lines.iter().rev() {
            match &line.step {
                Step::Call { into: Some(i), does: Does::Crate(call), .. }
                | Step::Try { into: Some(i), does: Does::Crate(call), .. }
                    if *i == source =>
                {
                    return matches!(call.gives, crate::imports::Shape::Tuple(_))
                        && call.borrows.is_empty()
                        && !call.gives.has(&crate::imports::Shape::is_reference);
                }

                Step::Name { into, place } if *into == source && place.path.is_empty() => {
                    source = place.root
                }
                Step::Put { place, .. } if place.root == source => return false,
                _ => {}
            }
        }
        false
    }

    /// Gives names to the items of a list, which has to have just as many.
    fn bind_list(&mut self, names: &[Names], got: Got) {
        let from = self.whole(got);
        let Type::List(item) = self.slots[from].ty.clone() else {
            self.misses("the items of this");
            return;
        };

        let does = Does::HasCount(names.len());
        self.push(Step::Call { into: None, does, args: vec![from] });
        for (at, one) in names.iter().enumerate() {
            let at = self.int(at as i64);
            let part = self.part(from, Link::Item(at), (*item).clone());
            self.bind(one, Got::One(part));
        }
    }

    /// An item as one value.
    fn whole(&mut self, got: Got) -> Slot {
        match got {
            Got::One(slot) => slot,
            Got::Several(parts) => {
                let parts: Vec<Slot> = parts.into_iter().map(|part| self.whole(part)).collect();
                let types = parts.iter().map(|part| self.slots[*part].ty.clone()).collect();
                self.make(Make::Tuple(parts), Type::Tuple(types))
            }
        }
    }

    /// A part of what is in a slot, in one of its own.
    pub fn part(&mut self, of: Slot, link: Link, ty: Type) -> Slot {
        let into = self.slot(ty);
        self.push(Step::Name { into, place: Place { root: of, path: vec![link] } });
        into
    }
}
