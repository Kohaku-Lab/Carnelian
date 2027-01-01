//! Asking whether two names lead to the same object never compares its contents.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// Both operands have already been evaluated, in order.
    pub(super) fn same_object(&mut self, a: Slot, b: Slot, not: bool) -> Expr {
        let (x, y) = (self.lent(a), self.lent(b));
        let (left, right) = (&self.body.slots[a].ty, &self.body.slots[b].ty);
        let (maybe_a, maybe_b) = (matches!(left, Type::Maybe(_)), matches!(right, Type::Maybe(_)));
        let same = match (maybe_a, maybe_b) {
            (false, false) => self.same_present(a, b, x, y),
            _ => {
                let u = if maybe_a { "Some(a)" } else { "a" };
                let v = if maybe_b { "Some(b)" } else { "b" };
                let both = self.same_present(a, b, Expr::name("a"), Expr::name("b"));
                let none = if maybe_a && maybe_b { "(None, None) => true, " } else { "" };
                Expr::Written(vec![
                    Ok("match (".to_owned()),
                    Err(x),
                    Ok(", ".to_owned()),
                    Err(y),
                    Ok(format!(") {{ ({u}, {v}) => ")),
                    Err(both),
                    Ok(format!(", {none}_ => false }}")),
                ])
            }
        };
        if not {
            Expr::Not(Box::new(same))
        } else {
            same
        }
    }

    /// A reference to a part knows its root and path. Whole objects have their own handles instead.
    fn same_present(&self, a: Slot, b: Slot, x: Expr, y: Expr) -> Expr {
        let (left, right) = (&self.body.slots[a].ty, &self.body.slots[b].ty);
        if self.stands(a) || self.stands(b) {
            return Expr::Call {
                function: "carnelian_std::own::same_place".to_owned(),
                args: vec![x, y],
            };
        }

        let rooted = |name: &crate::types::ClassName| {
            let mut all = self.program.classes.iter().chain(&self.program.others);
            all.any(|one| one.name.as_ref() == name && self.program.is_rooted(one))
        };

        let place = match left.bare() {
            Type::Iterator(_) => {
                return Expr::Call {
                    function: "std::cmp::PartialEq::eq".to_owned(),
                    args: vec![x, y],
                }
            }
            Type::Function(_) => {
                return Expr::Call { function: "std::rc::Rc::ptr_eq".to_owned(), args: vec![x, y] }
            }

            Type::Class(..) if self.program.has_kinds(left) || self.program.has_kinds(right) => {
                "crn::kin::place"
            }
            Type::Class(name, _) if rooted(name) => "crn::own::place",

            _ if left.bare().has_own_parts() => "crn::own::place",
            _ => "crn::place",
        };
        Expr::Call {
            function: "std::ptr::eq".to_owned(),
            args: vec![Expr::call(place, x), Expr::call(place, y)],
        }
    }
}
