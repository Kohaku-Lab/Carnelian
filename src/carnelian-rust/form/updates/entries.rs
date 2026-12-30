//! Dictionary operations that can use a borrowed key and create a value only on a miss.

use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::form::updates::finding::{Update, Updates};
use crate::homes::Homes;
use crate::program::Op;
use crate::steps::{Body, Does, Line, Link, Make, Slot, Step};
use crate::types::builtins::Method;
use crate::types::Type;

impl Updates {
    /// An empty list made for this call alone, with no user hash or comparison.
    pub(super) fn group(&mut self, lines: &[Line], body: &Body, reads: &[usize]) -> Option<()> {
        let [make, call, ..] = lines else { return None };
        let Step::Make { into, what: Make::List(items) } = &make.step else { return None };
        let Step::Call { into: Some(_), does: Does::Part(Method::SetDefault), args } = &call.step
        else {
            return None;
        };
        let [table, key, list] = args.as_slice() else { return None };
        if !items.is_empty() || list != into || reads[*list] != 1 || !can_borrow(body, *table, *key)
        {
            return None;
        }

        self.0.insert(make.number, Update::Absorbed);
        self.0.insert(call.number, Update::Group(*table, *key, *list));
        Some(())
    }

    /// The same table and key on both sides. On a miss, addition must succeed before a new entry is visible.
    pub(super) fn count(
        &mut self,
        lines: &[Line],
        body: &Body,
        homes: &Homes,
        reads: &[usize],
    ) -> Option<()> {
        let [start, get, step, add, put, ..] = lines else { return None };
        let Step::Make { into: first, what: Make::Int(a) } = start.step else { return None };
        let Step::Call { into: Some(old), does: Does::Part(Method::Get), args } = &get.step else {
            return None;
        };
        let [table, key, default] = args.as_slice() else { return None };
        let Step::Make { into: delta, what: Make::Int(b) } = step.step else { return None };
        if *default != first
            || homes.edits[put.number] != Some(get.number)
            || !can_borrow(body, *table, *key)
        {
            return None;
        }

        let Step::Call { into: Some(sum), does: Does::Compute(Op::Add), args } = &add.step else {
            return None;
        };
        let Step::Put { place, from } = &put.step else { return None };
        let [Link::Key(to)] = place.path.as_slice() else { return None };
        if table != &place.root || key != to || args != &[*old, delta] || from != sum {
            return None;
        }
        if body.slots[*old].ty != Type::Int || reads[*old] != 1 || reads[*sum] != 1 {
            return None;
        }

        if [first, delta].iter().any(|&i| reads[i] != 1 || body.slots[i].name.is_some()) {
            return None;
        }
        a.checked_add(b)?;
        for line in [start, get, step] {
            self.0.insert(line.number, Update::Absorbed);
        }
        self.0.insert(add.number, Update::Count(place.clone(), a, b));
        self.0.insert(put.number, Update::Absorbed);
        Some(())
    }
}

/// A key that can be borrowed for a single lookup without user code.
fn can_borrow(body: &Body, table: Slot, key: Slot) -> bool {
    !body.slots[table].ty.has_own_parts()
        && matches!(body.slots[key].ty, Type::Str | Type::Int | Type::Bytes)
}

impl Plain<'_> {
    /// An empty group that is created only the first time a key is seen.
    pub(super) fn group(&mut self, table: Slot, key: Slot, list: Slot) -> Expr {
        let value = self.behind(&self.body.slots[list].ty, Expr::NoItems);
        let make = Expr::Closure { params: vec![], value: Box::new(value) };
        let args = vec![self.key(key), make];
        let item = self.inside_changed(table).method("get_or_insert_ref_with", args);
        item.method("clone", vec![])
    }
}
