//! Slice bounds, container edits and sorting without a live loan across a comparison.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind};
use crate::homes::operation;
use crate::program::Comparison;
use crate::steps::{Does, Line, Slot, Step};
use crate::types::Type;

impl Plain<'_> {
    /// Places the present ends in their slots, preserving an absent end for a negative step.
    pub(super) fn slice(&mut self, line: &Line, does: &Does, slots: &[Slot]) -> Expr {
        let (has, mut next) = match does {
            Does::Slice { has } | Does::DeleteSlice { has } => (has, 1),
            Does::PutSlice { has } => (has, 2),
            _ => return self.no_rust("slice bounds"),
        };
        let ends = has.map(|present| {
            present.then(|| {
                next += 1;
                self.looked_at(slots[next - 1])
            })
        });

        if matches!(does, Does::Slice { .. }) {
            let text = self.body.slots[slots[0]].ty == Type::Str;
            let of = self.looked_at(slots[0]);
            return self.slice_read(of, text, ends);
        }
        let mut args = vec![self.moved_list(line, slots)];
        args.extend(ends.map(optional));
        let location = self.places.line(self.span);
        if !matches!(does, Does::PutSlice { .. }) {
            args.push(location);
            return self.help(Helper::SliceDel, args);
        }

        // The right side may be the same list. Finish reading it first.
        let name = self.names.fresh("items");
        let items = self.looked_at(slots[1]).method("to_vec", vec![]);
        let kind =
            StmtKind::Let { name: name.clone(), mutable: false, ty: None, value: Some(items) };
        args.extend([Expr::Name(name), location]);
        let value = self.help(Helper::SliceSet, args);
        Expr::Block { body: vec![self.at_hand(kind)], value: Box::new(value) }
    }

    /// A slice is another container, not a reference to the first one.
    fn slice_read(&mut self, of: Expr, text: bool, ends: [Option<Expr>; 3]) -> Expr {
        let [start, end, step] = ends;
        if let Some(step) = step {
            let helper = if text { Helper::TextSliceStep } else { Helper::SliceStep };
            let line = self.places.line(self.span);
            return self.help(helper, vec![of, optional(start), optional(end), step, line]);
        }

        let args = vec![of, start.unwrap_or(Expr::Int(0)), end.unwrap_or(Expr::Int(i64::MAX))];
        if text {
            self.help(Helper::TextSlice, args).to_text()
        } else {
            self.help(Helper::Slice, args).method("to_vec", vec![])
        }
    }

    /// An unpack checks the whole length before binding anything.
    pub(super) fn has_count(&mut self, slot: Slot, count: usize) -> Expr {
        let len = self.inside(slot).method("len", vec![]);
        let location = self.places.said(self.span);
        let one = format!("{location}there is 1 item for {count} names");
        let many = format!("{location}there are {{}} items for {count} names");
        let number = Expr::name("n");
        let one = Expr::call("panic!", Expr::Text(one));
        let many =
            Expr::Call { function: "panic!".into(), args: vec![Expr::Text(many), number.clone()] };

        let test =
            |n| Expr::binary(number.clone(), Sign::Comparison(Comparison::Equal), Expr::Int(n));
        let stop =
            Expr::Choose { condition: Box::new(test(1)), yes: Box::new(one), no: Box::new(many) };
        let check = Expr::Choose {
            condition: Box::new(test(count as i64)),
            yes: Box::new(Expr::Unit),
            no: Box::new(stop),
        };
        let kind = StmtKind::Let { mutable: false, name: "n".into(), ty: None, value: Some(len) };
        Expr::Block { body: vec![self.at_hand(kind)], value: Box::new(check) }
    }

    /// Named arguments are merged in evaluation order, without removing entries from the sources.
    pub(super) fn options(&mut self, slots: &[Slot], reserved: &[String]) -> Expr {
        let parts = slots.iter().map(|slot| self.inside(*slot).method("clone", vec![]));
        let parts = Expr::Array(parts.collect());
        let names = Expr::Array(reserved.iter().cloned().map(Expr::Text).collect());
        self.help(Helper::Options, vec![parts, names.borrow(), self.places.line(self.span)])
    }

    /// A slice edit or sort can move every item that still has a name.
    fn moved_list(&mut self, line: &Line, slots: &[Slot]) -> Expr {
        let Step::Call { does, into, .. } = &line.step else {
            return self.no_rust("moving this list");
        };
        let Some(mut contract) = operation(self.body, does, slots, *into) else {
            return self.no_rust("an unknown move");
        };
        contract.rust = "{0}";
        self.filled(&contract, line, (does, slots), *into)
    }

    /// The order of two entries or their keys, reversing comparisons rather than the resulting list.
    pub(super) fn sorted_items(
        &mut self,
        line: &Line,
        slots: &[Slot],
        keys: bool,
        reverse: bool,
    ) -> Expr {
        let key_slot = slots[usize::from(keys)];
        let Type::List(item) = &self.body.slots[key_slot].ty else { return self.no_rust("sort") };
        let order = if reverse {
            let backwards = self.looked_at(slots[1 + usize::from(keys)]);
            self.reversed_order(item, backwards)
        } else {
            self.words().order(item)
        };

        let name = self.names.fresh("sorting");
        let work = Expr::name(&name);
        let taken = Expr::call("std::mem::take", self.moved_list(line, slots));
        let kind = StmtKind::Let { name, mutable: true, ty: None, value: Some(taken) };
        let list = Expr::BorrowMut(Box::new(work.clone()));
        let sort = if keys {
            let keys = self.looked_at(key_slot).method("to_vec", vec![]);
            self.help(Helper::SortByKeys, vec![list.clone(), keys, order])
        } else {
            work.method("sort_by", vec![order])
        };

        let body = vec![self.at_hand(kind), self.at_hand(StmtKind::Value(sort))];
        let restore = vec![list, self.moved_list(line, slots), self.places.line(self.span)];
        let value = self.help(Helper::MoveAll, restore);
        Expr::Block { body, value: Box::new(value) }
    }

    /// Both comparator arguments have already been evaluated.
    fn reversed_order(&mut self, item: &Type, backwards: Expr) -> Expr {
        let a = self.names.fresh("left");
        let b = self.names.fresh("right");
        let yes = self.words().compare_items(item, Expr::name(&b), Expr::name(&a));
        let no = self.words().compare_items(item, Expr::name(&a), Expr::name(&b));
        let choose =
            Expr::Choose { condition: Box::new(backwards), yes: Box::new(yes), no: Box::new(no) };
        Expr::Closure { params: vec![a, b], value: Box::new(choose) }
    }
}

/// A bound of a slice, as a runtime option.
fn optional(value: Option<Expr>) -> Expr {
    value.map_or_else(|| Expr::name("None"), |one| Expr::call("Some", one))
}
