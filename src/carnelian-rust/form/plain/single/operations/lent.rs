//! Comparing and finding an object that has no pointer of its own, since it is only lent or stands right in
//! something else. The methods of its class take it wherever it stands.

use crate::contracts::Moves;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind};
use crate::homes::{name_of, Home, Layer};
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
        let ty = &self.body.slots[a].ty;
        let is_equality = matches!(op, Comparison::Equal | Comparison::Differs);
        if !is_equality || !self.program.has_kinds(ty) || ty != &self.body.slots[b].ty {
            return Some(Expr::binary(x, Sign::Comparison(op), y));
        }

        let handle = layout::stored(ty);
        let args = vec![self.at_hand_or_lent(a), self.at_hand_or_lent(b)];
        let same = Expr::Call { function: format!("crn::kin::same_at::<{handle}>"), args };
        Some(if op == Comparison::Differs { Expr::Not(Box::new(same)) } else { same })
    }

    /// Whether two objects that may be missing are equal, where one of them has no pointer.
    pub(super) fn compared_if_there(
        &mut self,
        slots: [Slot; 2],
        [x, y]: [&Expr; 2],
    ) -> Option<Expr> {
        let Type::Maybe(ty) = &self.body.slots[slots[0]].ty else { return None };
        let pointers = slots.map(|slot| !self.is_data(slot));
        let is_asked = self.has_equals(ty) || self.program.has_kinds(ty);
        if !matches!(**ty, Type::Class(..)) || pointers == [true, true] {
            return None;
        }

        let names = [("a", pointers[0]), ("b", pointers[1])];
        let same = if is_asked {
            let args = names.map(|(name, is_pointer)| match is_pointer {
                true => Expr::name(name),
                false => Expr::call("carnelian_std::own::Lent::new", Expr::name(name)).borrow(),
            });
            match self.equality(slots[0]) {
                Expr::Name(function) => vec![Err(Expr::Call { function, args: args.into() })],
                refused => vec![Err(refused)],
            }
        } else {
            let [one, other] = names.map(|(name, is_pointer)| match is_pointer {
                true => Expr::name(name).method("borrow", vec![]).deref(),
                false => Expr::name(name).deref(),
            });
            vec![Err(one), Ok(" == ".to_owned()), Err(other)]
        };

        let mut text = vec![
            Ok("match (".to_owned()),
            Err(x.clone()),
            Ok(", ".to_owned()),
            Err(y.clone()),
            Ok(") { (Some(a), Some(b)) => ".to_owned()),
        ];
        text.extend(same);
        text.push(Ok(", (a, b) => a.is_none() && b.is_none() }".to_owned()));
        Some(Expr::Written(text))
    }

    /// Whether an object that may be missing is here itself, and not a pointer to it.
    fn is_data(&self, slot: Slot) -> bool {
        let kind = self.homes.kinds[slot];
        let is_own = matches!(kind, Home::Item | Home::Own);
        is_own || self.homes.guests[slot] || matches!(kind, Home::View(Layer::Data))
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
        Some(Expr::block(vec![self.at_hand(at)], value))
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
        let hashed = self.taking_data(&self.body.slots[slot].ty, "__hash__", 1).map(Expr::Name);
        let hashed = hashed.unwrap_or_else(|| self.no_rust("this key, which is only lent"));
        self.needs(Helper::Seen);
        self.needs(Helper::SeenKey);
        let function = "crn::SeenKey::new".to_owned();
        Expr::Call { function, args: vec![one, equals, hashed] }.borrow()
    }

    /// The `__eq__` of a class, or a comparison of the fields.
    fn equality(&mut self, slot: Slot) -> Expr {
        let ty = self.body.slots[slot].ty.bare();
        if self.program.has_kinds(ty) {
            return Expr::Name(format!("crn::kin::same_at::<{}>", layout::stored(ty)));
        }
        if !self.has_equals(ty) {
            return Expr::name("|one, other| *one.borrow() == *other.borrow()");
        }
        let own = self.taking_data(ty, "__eq__", 2).map(Expr::Name);
        own.unwrap_or_else(|| self.no_rust("this comparison, whose `__eq__` keeps an object"))
    }

    /// The `__lt__` of the class of items that stand right in a list.
    pub(super) fn less_by_data(&mut self, item: &Type) -> Option<Expr> {
        let Type::Own(item) = item else { return None };
        let Some(function) = self.taking_data(item, "__lt__", 2) else {
            return Some(self.no_rust("this order, whose `__lt__` keeps an object"));
        };

        let lent = |name| Expr::call("carnelian_std::own::Lent::new", Expr::name(name)).borrow();
        let value = Box::new(Expr::Call { function, args: vec![lent("a"), lent("b")] });
        Some(Expr::Closure { params: vec!["a".to_owned(), "b".to_owned()], value })
    }

    /// A method of a class as a function, if it takes its first `count` arguments wherever they stand.
    fn taking_data(&self, ty: &Type, method: &str, count: usize) -> Option<String> {
        let ty = ty.bare();
        let Type::Class(class, _) = ty else { return None };
        let name = name_of(method, Some(&class.path));
        let takes = (0..count).all(|at| self.program.takes_anywhere(&name, at, ty));

        let data = layout::data_of(self.program, &class.path);
        takes.then(|| format!("{data}::{}", layout::method_name(method)))
    }
}
