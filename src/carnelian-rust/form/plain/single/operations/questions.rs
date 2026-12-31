//! Questions about two values, including exact comparisons at unlike numeric widths.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind};
use crate::form::words::contains_bytes;
use crate::homes::{Home, Layer};
use crate::layout;
use crate::program::Comparison;
use crate::steps::Slot;
use crate::types::{Size, Type};

impl Plain<'_> {
    /// The two values have already been computed in their written order.
    pub(super) fn comparison(&mut self, op: Comparison, a: Slot, b: Slot) -> Expr {
        let sign = Sign::Comparison(op);
        let (left, right) = (&self.body.slots[a].ty, &self.body.slots[b].ty);
        let x = self.examined(a);
        let y = self.examined(b);
        if matches!(op, Comparison::Equal | Comparison::Differs) {
            if let Some(asked) = self.asks_itself(left, op == Comparison::Differs, [&x, &y]) {
                return asked;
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
    fn asks_itself(&self, ty: &Type, is_turned: bool, [x, y]: [&Expr; 2]) -> Option<Expr> {
        let turn = |asked: Expr| if is_turned { Expr::Not(Box::new(asked)) } else { asked };
        if self.has_equals(ty) {
            return Some(turn(x.clone().method("equals", vec![y.clone()])));
        }

        // The class of each alternative, with the pattern for it.
        let cases: Vec<String> = match (ty, ty.union()) {
            (Type::Maybe(inner), None) if self.has_equals(inner) => vec!["Some".to_owned()],
            (Type::Enum(_), Some(one)) => {
                let own = one.members.iter().filter(|member| self.has_equals(member));
                let name = layout::type_name(&one.name);
                own.map(|member| format!("{name}::{}", layout::variant_name(&member.tag())))
                    .collect()
            }
            _ => return None,
        };

        if cases.is_empty() {
            return None;
        }
        let (not, sign) = if is_turned { ("!", "!=") } else { ("", "==") };
        let mut text = Vec::new();
        for case in cases {
            text.push(Ok(format!("if let ({case}(a), {case}(b)) = (")));
            text.extend([Err(x.clone()), Ok(", ".to_owned()), Err(y.clone())]);
            text.push(Ok(format!(") {{ {not}a.equals(b) }} else ")));
        }

        text.push(Ok("{ ".to_owned()));
        text.extend([Err(x.clone()), Ok(format!(" {sign} ")), Err(y.clone())]);
        text.push(Ok(" }".to_owned()));
        Some(Expr::Written(text))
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
        if self.homes.kinds[slot] == Home::Item || self.cells.contains_key(&slot) {
            return self.looked_at(slot);
        }
        self.examined(slot)
    }

    /// Membership compares the stored key, not the data behind its pointer.
    pub(super) fn contains_item(&mut self, of: Slot, item: Slot) -> Expr {
        let list = self.examined(of);
        let ty = &self.body.slots[item].ty;
        let wanted = &self.body.slots[of].ty;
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

    /// A conversion to the type named at the destination.
    pub(super) fn converted_slot(&mut self, value: Expr, source: &Type, target: &Type) -> Expr {
        let line = self.places.line(self.span);
        match (source, target) {
            (Type::BigInt, Type::Float) => {
                let float = Expr::call("carnelian_std::bigint::float", value.borrow());
                self.help(Helper::BigResult, vec![float, line])
            }
            (Type::Sized(Size::U64 | Size::Usize), Type::Int) => {
                self.help(Helper::Count, vec![value, line])
            }
            (_, Type::Float) => value.cast("f64"),
            (_, Type::Int) => value.cast("i64"),
            (_, Type::Sized(Size::F32)) => value.cast("f32"),

            (_, Type::Sized(_)) => {
                self.needs(Helper::Fit);
                Expr::HelpAs {
                    helper: Helper::Fit,
                    ty: layout::stored(target),
                    args: vec![value, line],
                }
            }
            (_, Type::Distinct(name, _)) => Expr::call(&layout::type_name(name), value),
            (_, Type::Any(..)) => {
                let pointer = match source {
                    Type::Any(..) => value,
                    Type::Int | Type::Float | Type::Sized(_) => {
                        let function = format!("std::rc::Rc::<{}>::new", layout::stored(source));
                        Expr::call(&function, value)
                    }
                    _ => Expr::call("std::rc::Rc::new", value),
                };
                Expr::As { value: Box::new(pointer), ty: layout::stored(target) }
            }
            _ => self.no_rust("this conversion"),
        }
    }

    /// A variant question tests just the tag, without moving any of the contents.
    pub(super) fn is_variant(&mut self, slot: Slot, variant: &str) -> Expr {
        let ty = &self.body.slots[slot].ty;
        let Type::Enum(one) = ty.bare() else { return self.no_rust("this variant test") };
        let path = layout::type_name(&one.name);
        let name = layout::variant_name(variant);
        let mut pattern = if one.members.is_empty() {
            format!("{path}::{name} {{ .. }}")
        } else {
            format!("{path}::{name}(..)")
        };

        if matches!(ty, Type::Maybe(_)) {
            pattern = format!("Some({pattern})");
        }
        Expr::Matches { value: Box::new(self.looked_at(slot)), pattern }
    }

    /// A type question asks the trait object for the identity of the concrete type.
    pub(super) fn instance(&mut self, slot: Slot, target: &Type) -> Expr {
        let of = self.looked_at(slot);
        let ty = layout::stored(target);
        let id = Expr::Call { function: format!("std::any::TypeId::of::<{ty}>"), args: vec![] };
        if let Type::Any(name, is_class) = &self.body.slots[slot].ty {
            let owner = layout::any_name(name, *is_class);
            return Expr::Call { function: format!("{owner}::__crn_is"), args: vec![of, id] };
        }
        of.method("__crn_is", vec![id])
    }
}

/// Compares an integer of any size with a float in the given order.
fn compare_big(name: &str, left: Expr, right: Expr) -> Expr {
    Expr::Call { function: format!("carnelian_std::bigint::{name}"), args: vec![left, right] }
}
