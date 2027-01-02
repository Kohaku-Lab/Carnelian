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
        let place = self.identity_place(left, right);
        let named = |slot: Slot| {
            let value = &self.body.slots[slot];
            value.name.is_some() && !value.lambda && !self.cells.contains_key(&slot)
        };

        // Bind computed handles first: `place` can make a generic lookup infer Shared<T> instead of Ref<T>.
        let same = if !maybe_a && !maybe_b && place == Some(SHARED) && named(a) && named(b) {
            same_present(place, x, y)
        } else {
            let u = if maybe_a { "Some(a)" } else { "a" };
            let v = if maybe_b { "Some(b)" } else { "b" };
            let rest = match (maybe_a, maybe_b) {
                (true, true) => ", (None, None) => true, _ => false",
                (false, false) => "",
                _ => ", _ => false",
            };
            Expr::Written(vec![
                Ok("match (".to_owned()),
                Err(x),
                Ok(", ".to_owned()),
                Err(y),
                Ok(format!(") {{ ({u}, {v}) => ")),
                Err(same_present(place, Expr::name("a"), Expr::name("b"))),
                Ok(format!("{rest} }}")),
            ])
        };
        if not {
            Expr::Not(Box::new(same))
        } else {
            same
        }
    }

    /// The address behind each handle. An iterator compares its own progress handle directly.
    fn identity_place(&self, left: &Type, right: &Type) -> Option<&'static str> {
        let rooted = |name: &crate::types::ClassName| {
            let mut all = self.program.classes.iter().chain(&self.program.others);
            all.any(|one| one.name.as_ref() == name && self.program.is_rooted(one))
        };

        match left.present_type() {
            Type::Iterator(_) => None,
            Type::Class(..) if self.program.has_kinds(left) || self.program.has_kinds(right) => {
                Some("crn::kin::place")
            }
            Type::Class(name, _) if rooted(name) => Some("crn::own::place"),
            ty if ty.has_own_parts() => Some("crn::own::place"),
            _ => Some(SHARED),
        }
    }
}

/// The address of an ordinary shared handle.
const SHARED: &str = "crn::place";

/// Compare the handles themselves, not the values behind them.
fn same_present(place: Option<&str>, x: Expr, y: Expr) -> Expr {
    let Some(place) = place else {
        return Expr::Call { function: "std::cmp::PartialEq::eq".to_owned(), args: vec![x, y] };
    };
    Expr::Call {
        function: "std::ptr::eq".to_owned(),
        args: vec![Expr::call(place, x), Expr::call(place, y)],
    }
}
