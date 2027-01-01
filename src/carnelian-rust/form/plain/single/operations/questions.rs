//! Questions about two values, including exact comparisons at unlike numeric widths.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind};
use crate::form::words::contains_bytes;
use crate::homes::{Home, Layer};
use crate::layout;
use crate::program::Comparison;
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// The two values have already been computed in their written order.
    pub(super) fn comparison(&mut self, op: Comparison, a: Slot, b: Slot) -> Expr {
        if matches!(op, Comparison::Is | Comparison::IsNot) {
            return self.same_object(a, b, op == Comparison::IsNot);
        }
        let sign = Sign::Comparison(op);
        let (left, right) = (&self.body.slots[a].ty, &self.body.slots[b].ty);
        let x = self.examined(a);
        let y = self.examined(b);
        if matches!(op, Comparison::Equal | Comparison::Differs) {
            let handles = !self.stands(a) && !self.stands(b);
            let asked = self.compared_if_there([a, b], [&x, &y]);
            if let Some(asked) = asked.or_else(|| self.asks_itself(left, handles, [&x, &y])) {
                return if op == Comparison::Differs { Expr::Not(Box::new(asked)) } else { asked };
            }
        }

        if let Some(result) = crate::form::words::lexicographic(left, op, &x, &y) {
            return result;
        }
        if let Some(compared) = self.compared_by_data(op, a, b) {
            return compared;
        }

        let zero = Expr::Float(0.0);
        let result = match (left, right) {
            (Type::Int, Type::Float) => self.help(Helper::Exact, vec![x, y]),
            (Type::Float, Type::Int) => {
                let diff = self.help(Helper::Exact, vec![y, x]);
                return Expr::binary(zero, sign, diff);
            }

            (Type::BigInt, Type::Float) => compare_big("compare", x, y),
            (Type::Float, Type::BigInt) => compare_big("compare_float", x, y),
            (Type::Set(_), Type::Set(_)) => {
                let method = match op {
                    Comparison::Less => "is_proper_subset",
                    Comparison::LessOrEqual => "is_subset",
                    Comparison::Greater => "is_proper_superset",
                    Comparison::GreaterOrEqual => "is_superset",
                    _ => return Expr::binary(x, sign, y),
                };
                return x.method(method, vec![y]);
            }

            _ => return Expr::binary(x, sign, y),
        };
        Expr::binary(result, sign, zero)
    }

    /// Two objects whose class has an `__eq__`, which also runs for one and the same. Everywhere else, such as in
    /// a list, an object is equal to itself, and that is what `==` of Rust says.
    fn asks_itself(&self, ty: &Type, handles: bool, [x, y]: [&Expr; 2]) -> Option<Expr> {
        let inner = |part| self.asks_itself(part, true, [&Expr::name("a"), &Expr::name("b")]);
        let mut cases = Vec::new();
        match ty {
            Type::Class(..) if self.has_equals(ty) || handles && self.program.has_kinds(ty) => {
                return Some(self.equals(ty, x.clone(), y.clone()));
            }
            Type::Maybe(part) => cases.push(("Some".to_owned(), inner(part)?)),
            _ => {
                let union = ty.union()?;
                let name = layout::type_name(&union.name);

                for part in &union.members {
                    if let Some(asked) = inner(part) {
                        let case = layout::variant_name(&part.tag());
                        cases.push((format!("{name}::{case}"), asked));
                    }
                }
            }
        }

        if cases.is_empty() {
            return None;
        }
        let mut text = vec![
            Ok("match (".to_owned()),
            Err(x.clone()),
            Ok(", ".to_owned()),
            Err(y.clone()),
            Ok(") { ".to_owned()),
        ];

        for (case, asked) in cases {
            text.push(Ok(format!("({case}(a), {case}(b)) => ")));
            match asked {
                Expr::Written(inner) => text.extend(inner),
                call => text.push(Err(call)),
            }
            text.push(Ok(", ".to_owned()));
        }
        text.push(Ok("(a, b) => a == b }".to_owned()));
        Some(Expr::Written(text))
    }

    /// Asks two of a class whether they are equal. `y` is a reference.
    fn equals(&self, ty: &Type, x: Expr, y: Expr) -> Expr {
        if self.program.has_kinds(ty) {
            return Expr::Call {
                function: "crn::kin::equal".to_owned(),
                args: vec![x.borrow(), y],
            };
        }

        let above = ty.key().and_then(|name| layout::compared_as(self.program, name, "__eq__"));
        let y = match above {
            Some(handle) => {
                Expr::call(&format!("{handle}::from"), y.method("clone", vec![])).borrow()
            }
            None => y,
        };
        x.method("equals", vec![y])
    }

    /// Whether a type is a class with an `__eq__` of its own.
    pub(super) fn has_equals(&self, ty: &Type) -> bool {
        let Type::Class(name, _) = ty else { return false };
        let mut all = self.program.classes.iter().chain(&self.program.others);
        !name.is_error && all.any(|one| one.name == *name && one.says.equal)
    }

    /// Never run an element's comparison or display method under the container's loan.
    pub(super) fn examined(&mut self, slot: Slot) -> Expr {
        let ty = &self.body.slots[slot].ty;
        if matches!(ty, Type::Class(id, _) if !id.is_error) {
            return self.lent(slot);
        }
        let value = self.looked_at(slot);
        if matches!(ty, Type::Str) && self.homes.kinds[slot] == crate::homes::Home::Value {
            return self.name(slot).method("as_str", vec![]);
        }
        if !ty.has(&|t| matches!(t, Type::Class(..) | Type::Enum(_) | Type::Param(_))) {
            return value;
        }

        let copy = match ty {
            Type::List(_) => value.method("to_vec", vec![]),
            Type::Set(_) | Type::Dict(..) => value.method("clone", vec![]),
            _ => return value,
        };
        self.note_together(slot);
        let name = self.names.fresh("snapshot");
        let kind =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(copy) };
        Expr::block(vec![self.at_hand(kind)], Expr::Name(name)).borrow()
    }

    /// What becomes text. A pointer says which one it is, so that what holds itself is written once.
    pub(super) fn written(&mut self, slot: Slot) -> Expr {
        let ty = &self.body.slots[slot].ty;
        let is_shared = matches!(self.homes.kinds[slot], Home::Shared | Home::View(Layer::Pointer));
        let is_round = matches!(ty, Type::List(_) | Type::Set(_) | Type::Dict(..));

        if is_round && is_shared {
            return if contains_bytes(ty) { self.looked_at(slot) } else { self.lent(slot) };
        }
        // The name of what stands right in something is a place, and not the object.
        let is_item = self.homes.kinds[slot] == Home::Item || self.stands(slot);
        if is_item || self.cells.contains_key(&slot) {
            return self.looked_at(slot);
        }
        self.examined(slot)
    }

    /// Membership compares the stored key, not the data behind its pointer.
    pub(super) fn contains_item(&mut self, of: Slot, item: Slot) -> Expr {
        let list = self.examined(of);
        let ty = &self.body.slots[item].ty;
        let wanted = &self.body.slots[of].ty;
        if self.body.slots[of].kind == crate::steps::Kind::TextChoices {
            let text = self.examined(item);
            let key = match self.homes.kinds[item] {
                crate::homes::Home::View(_) => text,
                _ => text.method("as_ref", vec![]),
            };
            return list.method("contains", vec![key.borrow()]);
        }

        if *wanted == Type::Str {
            let text = self.looked_at(item);
            return list.method("contains", vec![text]);
        }
        if *wanted == Type::Bytes {
            let number = self.looked_at(item);
            let byte = Expr::call("u8::try_from", number);
            let fits = list.method("contains", vec![Expr::name("byte").borrow()]);
            let test = Expr::Closure { params: vec!["byte".into()], value: Box::new(fits) };
            return byte.method("is_ok_and", vec![test]);
        }

        if let Type::List(inner) = wanted {
            if matches!(inner.as_ref(), Type::Sized(_)) && inner.as_ref() != ty {
                let target = layout::stored(ty);
                let part = Expr::As { value: Box::new(Expr::name("item").deref()), ty: target };
                let eq =
                    Expr::binary(part, Sign::Comparison(Comparison::Equal), self.looked_at(item));
                let test = Expr::Closure { params: vec!["item".into()], value: Box::new(eq) };
                return list.method("iter", vec![]).method("any", vec![test]);
            }
        }

        if self.stands(item) && matches!(wanted, Type::List(_)) {
            let name = self.names.fresh("entry");
            let is_it = self.seen_object(item).method("is", vec![Expr::name(&name)]);
            let test = Expr::Closure { params: vec![name], value: Box::new(is_it) };
            return list.method("iter", vec![]).method("any", vec![test]);
        }

        let key = self.key(item);
        if let Type::List(inner) = wanted {
            // A number is what it says. A float may be none at all, and still be the one that is there.
            if matches!(inner.as_ref(), Type::Int | Type::Bool) && inner.as_ref() == ty {
                return list.method("contains", vec![key]);
            }

            let name = self.names.fresh("entry");
            let entry = Expr::name(&name);
            let (entry, key) = match inner.as_ref() {
                Type::List(_) | Type::Dict(..) | Type::Set(_) => {
                    let data = entry.method("borrow", vec![]).deref().borrow();
                    (data, self.looked_at(item))
                }
                _ => (entry, key),
            };

            let eq = Expr::binary(entry, Sign::Comparison(Comparison::Equal), key);
            let test = Expr::Closure { params: vec![name], value: Box::new(eq) };
            return list.method("iter", vec![]).method("any", vec![test]);
        }
        let method = if matches!(wanted, Type::Dict(..)) { "contains_key" } else { "contains" };
        list.method(method, vec![key])
    }
}

/// Compares an integer of any size with a float in the given order.
fn compare_big(name: &str, left: Expr, right: Expr) -> Expr {
    Expr::Call { function: format!("carnelian_std::bigint::{name}"), args: vec![left, right] }
}
