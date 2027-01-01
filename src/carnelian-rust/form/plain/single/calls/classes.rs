//! Calls of the methods of the program, and what depends on the class that an object has.

use crate::check::methods_name;
use crate::contracts::Use;
use crate::form::declarations::on_str;
use crate::form::plain::single::calls::in_brackets;
use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{Home, Uses, Want};
use crate::layout;
use crate::steps::{Does, Line, Slot};
use crate::types::Type;

impl Plain<'_> {
    /// An argument that may stand anywhere, where what is done depends on the class of the object.
    pub(super) fn asked_first(&self, does: &Does, args: &[Slot]) -> Option<Slot> {
        let passes_on = |at: usize| match does {
            Does::Method { name, .. } => at > 0 || name == "__eq__",
            Does::Static { by_object, .. } => !by_object || at + 1 < args.len(),
            Does::Function { .. } => true,
            _ => false,
        };
        let is_open = |slot: Slot| {
            let kept = &self.body.slots[slot];
            let is_me = kept.name.as_deref() == Some("self");
            self.anywhere[slot] && !is_me && self.program.has_kinds(&kept.ty)
        };

        let mut all = args.iter().enumerate().filter(|(at, _)| !passes_on(*at));
        all.find(|(_, slot)| is_open(**slot) && !self.settled.contains(slot)).map(|(_, slot)| *slot)
    }

    /// The same step for an object behind a handle, and for one that stands right in something else.
    pub(super) fn made_for_both(&mut self, line: &Line, slot: Slot) -> Expr {
        let handle = layout::stored(self.body.slots[slot].ty.bare());
        let name = self.names.of(slot).to_owned();
        let place = self.place_of(slot);

        let cell = self.cells.remove(&slot);
        self.anywhere[slot] = false;
        let behind = self.made(line);
        self.anywhere[slot] = true;
        if let Some(cell) = cell {
            self.cells.insert(slot, cell);
        }

        self.settled.insert(slot);
        let inside = self.made(line);
        self.settled.remove(&slot);
        let found = Expr::call(&format!("crn::kin::at::<{handle}>"), place);
        Expr::Choose {
            condition: Box::new(Expr::IsLet {
                pattern: format!("Some({name})"),
                value: Box::new(found),
            }),
            yes: Box::new(behind),
            no: Box::new(inside),
        }
    }

    /// A constant or a method of a class itself. An object that was asked says which class it is.
    pub(super) fn of_class(
        &mut self,
        line: &Line,
        does: &Does,
        args: &[Slot],
        into: Option<Slot>,
    ) -> Expr {
        match does {
            Does::OfClass { class, name, lazy } => {
                let Some(into) = into else { return self.no_rust("a constant for nobody") };
                let by = (!self.settled.contains(&args[0])).then(|| self.name(args[0]));
                self.constant(into, Some(class), name, (*lazy, by))
            }
            Does::Static { class, name, open, by_object: true, .. }
                if !self.settled.contains(args.last().expect("an object")) =>
            {
                let (of, args) = args.split_last().expect("an object");
                let args = self.arguments(line, args, open, 0);
                let of = Expr::call("crn::kin::ask", self.lent(*of));
                let function = layout::by_object(self.program, class, &layout::method_name(name));
                Expr::Call { function, args: std::iter::once(of).chain(args).collect() }
            }

            Does::Static { class, class_types, name, types, open, by_object, .. } => {
                let args = &args[..args.len() - usize::from(*by_object)];
                let args = self.arguments(line, args, open, 0);
                let class = self.owner(class) + &in_brackets(class_types);
                let name = layout::method_name(name);
                Expr::Call { function: format!("{class}::{name}{}", in_brackets(types)), args }
            }
            _ => self.no_rust("this of a class"),
        }
    }

    /// The copy of an object that stands right in something else, and so is of the class of its type.
    pub(super) fn clone_inside(&mut self, slot: Slot) -> Expr {
        let handle = layout::stored(&self.body.slots[slot].ty);
        let data = self.looked_at(slot);
        let copy = Expr::call("carnelian_std::Apart::apart", data);
        Expr::call(&format!("{handle}::from"), copy)
    }

    /// A call through a handle or on the object's data.
    pub(super) fn method(&mut self, line: &Line, does: &Does, args: &[Slot]) -> Expr {
        let Does::Method { class, name, types, open, changes, .. } = does else {
            return self.no_rust("this method");
        };

        if let Some(read) = self.read_pair(class, name, args) {
            return read;
        }
        let borrowed = self.body.slots[args[0]].ty == Type::Str
            && self.program.added.iter().any(|one| {
                one.key == *class
                    && one.methods.iter().any(|method| method.name == *name)
                    && on_str(one)
            });

        let is_open = self.program.parents.contains(class);
        if name == "__eq__" && is_open && args.iter().any(|slot| self.stands(*slot)) {
            let args = args.iter().map(|slot| self.at_hand_or_lent(*slot)).collect();
            let function = format!("crn::kin::same_at::<{}>", self.owner(class));
            return Expr::Call { function, args };
        }

        let name = layout::method_name(name);
        if self.payloads.projected.contains(&args[0]) {
            let values = self.arguments(line, args, open, 1);
            return self.projected_method(args[0], &(name + &in_brackets(types)), values);
        }
        let owned = self.body.slots[args[0]].kind == crate::steps::Kind::WorkerRecord;
        if owned || self.is_in_enum(args[0]) || self.stands(args[0]) {
            let me = if owned && changes.contains(&0) {
                let data = Expr::BorrowMut(Box::new(self.name(args[0])));
                Expr::call("carnelian_std::own::LentMut::new", data).borrow()
            } else {
                self.at_hand_or_lent(args[0])
            };
            let args = self.arguments(line, args, open, 1);
            let function = format!("{}::{name}", layout::data_of(self.program, class));
            return Expr::Call { function, args: std::iter::once(me).chain(args).collect() };
        }

        if borrowed {
            let me = self.looked_at(args[0]);
            let args = self.arguments(line, args, open, 1);
            let extension = methods_name(class);
            let function = format!("<str as {extension}>::{name}{}", in_brackets(types));
            return Expr::Call { function, args: std::iter::once(me).chain(args).collect() };
        }

        // Which of two is asked first depends on what they are.
        let is_equality = name == "equals" && self.program.parents.contains(class);
        let of = self.receiver(line, args[0]);
        let args = self.arguments(line, args, open, 1);
        if is_equality {
            let args = std::iter::once(of.borrow()).chain(args).collect();
            return Expr::Call { function: "crn::kin::equal".to_owned(), args };
        }
        of.own_method(&(name + &in_brackets(types)), args)
    }

    /// Uses a method on data where the receiver is already open and both objects are borrowed.
    fn read_pair(&mut self, class: &str, name: &str, args: &[Slot]) -> Option<Expr> {
        let [left, right] = *args else { return None };
        self.open.iter().find(|(one, _)| *one == left)?;

        let direct = |i: Slot| {
            self.is_behind(i)
                && !self.stands(i)
                && !self.cells.contains_key(&i)
                && matches!(self.homes.kinds[i], Home::View(_))
                && matches!(&self.body.slots[i].ty, Type::Class(ty,_) if ty.path == class)
        };
        if !direct(left) || !direct(right) {
            return None;
        }

        let function = self.sources.readers.use_pair(class, name)?;
        let args = vec![self.inside(left).borrow(), self.inside(right).borrow()];
        Some(Expr::Call { function, args })
    }

    /// The object that a method belongs to.
    fn receiver(&mut self, line: &Line, of: Slot) -> Expr {
        if self.body.slots[of].ty == Type::Str && matches!(self.homes.kinds[of], Home::View(_)) {
            self.note_kept(of);
            return self.inside(of).to_text();
        }
        match Uses::of(self.body, &line.step).wants[0].1 {
            Want::Pointer => self.name(of),
            Want::Use(Use::Change) => self.inside_changed(of),
            _ => self.inside(of),
        }
    }
}
