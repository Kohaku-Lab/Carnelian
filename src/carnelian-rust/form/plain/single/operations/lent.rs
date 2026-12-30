//! Comparing and finding an object that has no pointer of its own, since it is only lent or stands right in
//! something else. The methods of its class take it wherever it stands.

use crate::contracts::Moves;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind};
use crate::homes::name_of;
use crate::layout;
use crate::program::Comparison;
use crate::steps::{Does, Slot};
use crate::types::builtins::Method;
use crate::types::Type;

impl Plain<'_> {
    /// Whether two objects have the same fields, where one of them has no pointer.
    pub(super) fn compared_by_data(&mut self, op: Comparison, a: Slot, b: Slot) -> Option<Expr> {
        if !self.stands(a) && !self.stands(b) {
            return None;
        }
        let (x, y) = (self.looked_at(a), self.looked_at(b));
        Some(Expr::binary(x, Sign::Comparison(op), y))
    }

    /// A method of a list that looks for such an object.
    pub(in crate::form::plain::single) fn looked_for(
        &mut self,
        does: &Does,
        args: &[Slot],
    ) -> Option<Expr> {
        let Does::Part(method @ (Method::Count | Method::Index | Method::Remove)) = does else {
            return None;
        };
        let is_list = matches!(self.body.slots[args[0]].ty.bare(), Type::List(_));
        if !is_list || !self.stands(args[1]) {
            return None;
        }

        let all = self.looked_at(args[0]);
        let all = self.help(Helper::Among, vec![all]).borrow();
        let one = self.seen_object(args[1]).borrow();
        if *method == Method::Count {
            return Some(self.help(Helper::ListCount, vec![all, one]));
        }

        let end = |at: usize, none: &str| match args.get(at) {
            Some(slot) => self.name(*slot),
            None => Expr::name(none),
        };
        let (from, to) = (end(2, "0"), end(3, "i64::MAX"));
        let line = self.places.line(self.span);
        let found = self.help(Helper::ListIndex, vec![all, one, from, to, line]);
        if *method == Method::Index {
            return Some(found);
        }

        let of = match self.has_names(args[0]) {
            true => self.asked(args[0], Moves::All, args),
            false => self.inside_changed(args[0]),
        };
        // It is found before the list is open to change.
        let name = self.names.fresh("at");
        let found = Some(found.cast("usize"));
        let at = StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: found };
        let value = Expr::call("drop", of.method("remove", vec![Expr::Name(name)]));
        Some(Expr::Block { body: vec![self.at_hand(at)], value: Box::new(value) })
    }

    /// Such an object with what says that another one is equal to it.
    pub(super) fn seen_object(&mut self, slot: Slot) -> Expr {
        let (one, equals) = (self.lent(slot), self.equality(slot));
        self.needs(Helper::Seen);
        Expr::Call { function: "crn::Seen::new".to_owned(), args: vec![one, equals] }
    }

    /// The same for a key of a dict or a set.
    pub(in crate::form::plain::single) fn seen_key(&mut self, slot: Slot) -> Expr {
        let (one, equals) = (self.lent(slot), self.equality(slot));
        let hashed = self.taking_data(slot, "__hash__", 1);
        let hashed = hashed.unwrap_or_else(|| self.no_rust("this key, which is only lent"));
        self.needs(Helper::Seen);
        self.needs(Helper::SeenKey);
        let function = "crn::SeenKey::new".to_owned();
        Expr::Call { function, args: vec![one, equals, hashed] }.borrow()
    }

    /// The `__eq__` of a class, or a comparison of the fields.
    fn equality(&mut self, slot: Slot) -> Expr {
        if !self.has_equals(&self.body.slots[slot].ty) {
            return Expr::name("|one, other| *one.borrow() == *other.borrow()");
        }
        let own = self.taking_data(slot, "__eq__", 2);
        own.unwrap_or_else(|| self.no_rust("this comparison, whose `__eq__` keeps an object"))
    }

    /// A method of a class as a function, if it takes its first `count` arguments wherever they stand.
    fn taking_data(&self, slot: Slot, method: &str, count: usize) -> Option<Expr> {
        let ty = self.body.slots[slot].ty.bare();
        let Type::Class(class, _) = ty else { return None };
        let name = name_of(method, Some(&class.path));
        let takes = (0..count).all(|at| self.program.takes_anywhere(&name, at, ty));

        let data = layout::data_of(self.program, &class.path);
        takes.then(|| Expr::Name(format!("{data}::{}", layout::method_name(method))))
    }
}
