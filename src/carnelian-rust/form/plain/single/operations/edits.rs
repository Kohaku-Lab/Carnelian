//! Slice bounds, container edits and sorting without a live loan across a comparison.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Sign, StmtKind, Why};
use crate::form::words;
use crate::homes::operation;
use crate::program::Comparison;
use crate::steps::{Does, Line, Make, Slot, Step};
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
            if matches!(self.body.slots[slots[0]].ty, Type::Rust(_)) {
                return self.slice_read(of, false, ends, true);
            }

            let borrowed = self.sources.windows.contains(&line.number)
                && (self.open.iter().any(|(root, _)| *root == slots[0])
                    || self.homes.kinds[slots[0]]
                        == crate::homes::Home::View(crate::homes::Layer::Data));
            if !borrowed {
                self.sources.windows.remove(&line.number);
            }
            return self.slice_read(of, text, ends, borrowed);
        }

        let mut args = vec![self.moved_list(line, slots)];
        args.extend(ends.map(optional));
        let location = self.places.line(self.span);
        if !matches!(does, Does::PutSlice { .. }) {
            args.push(location);
            return self.help(Helper::SliceDel, args);
        }

        // The right side may be the same list. Finish reading it first.
        self.note_together(slots[1]);
        let name = self.names.fresh("items");
        let items = self.looked_at(slots[1]).method("to_vec", vec![]);
        let kind =
            StmtKind::Let { name: name.clone(), mutable: false, ty: None, value: Some(items) };
        args.extend([Expr::Name(name), location]);
        let value = self.help(Helper::SliceSet, args);
        Expr::block(vec![self.at_hand(kind)], value)
    }

    /// A new container, or just a view during one quiet walk.
    fn slice_read(
        &mut self,
        of: Expr,
        text: bool,
        ends: [Option<Expr>; 3],
        borrowed: bool,
    ) -> Expr {
        let [start, end, step] = ends;
        if let Some(step) = step {
            let helper = if text { Helper::TextSliceStep } else { Helper::SliceStep };
            let line = self.places.line(self.span);
            return self.help(helper, vec![of, optional(start), optional(end), step, line]);
        }

        let args = vec![of, start.unwrap_or(Expr::Int(0)), end.unwrap_or(Expr::name("i64::MAX"))];
        if borrowed {
            return self.help(Helper::Slice, args);
        }
        self.note_whole(self.span, Type::None, Why::Together);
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
        Expr::block(vec![self.at_hand(kind)], check)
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
        let backwards = reverse.then(|| slots[1 + usize::from(keys)]);
        let keyed = keys.then_some(key_slot);
        if words::asks(item) {
            let reverse = backwards.map_or(Expr::Bool(false), |slot| self.looked_at(slot));
            let less = self.less_by_data(item).unwrap_or_else(|| words::less(item));
            return self.sorted_outside(line, slots, |this, work| {
                let list = Expr::BorrowMut(Box::new(work));
                if let Some(key) = keyed {
                    let keys = this.looked_at(key).method("to_vec", vec![]);
                    return this.help(Helper::KeysByLess, vec![list, keys, reverse, less]);
                }
                this.help(Helper::ByLess, vec![list, reverse, less])
            });
        }

        let order = match backwards.map(|slot| (slot, self.is_always(slot))) {
            Some((_, Some(true))) if self.sorts => self.words().reverse_order(item),
            Some((_, Some(false))) if self.sorts => self.words().order(item),
            Some((slot, _)) => {
                let backwards = self.looked_at(slot);
                self.reversed_order(item, backwards)
            }
            None => self.words().order(item),
        };

        if self.sorts && is_quiet(item) && !self.body.slots[slots[0]].ty.has_own_parts() {
            return self.sorted_there(line, slots, keyed, order);
        }
        self.sorted_outside(line, slots, |this, work| {
            if let Some(key) = keyed {
                let keys = this.looked_at(key).method("to_vec", vec![]);
                let list = Expr::BorrowMut(Box::new(work));
                return this.help(Helper::SortByKeys, vec![list, keys, order]);
            }
            work.method("sort_by", vec![order])
        })
    }

    /// A comparison sees an empty list and can run without a loan of the source.
    fn sorted_outside(
        &mut self,
        line: &Line,
        slots: &[Slot],
        sort: impl FnOnce(&mut Self, Expr) -> Expr,
    ) -> Expr {
        let name = self.names.fresh("sorting");
        let work = Expr::name(&name);
        let taken = Expr::call("std::mem::take", self.moved_list(line, slots));
        let kind = StmtKind::Let { name, mutable: true, ty: None, value: Some(taken) };
        let list = Expr::BorrowMut(Box::new(work.clone()));
        let sort = sort(self, work);

        let body = vec![self.at_hand(kind), self.at_hand(StmtKind::Value(sort))];
        let restore = vec![list, self.moved_list(line, slots), self.places.line(self.span)];
        let value = self.help(Helper::MoveAll, restore);
        Expr::block(body, value)
    }

    /// The same where no line of the program runs meanwhile, so that nobody can see the list.
    fn sorted_there(
        &mut self,
        line: &Line,
        slots: &[Slot],
        keys: Option<Slot>,
        order: Expr,
    ) -> Expr {
        let list = self.moved_list(line, slots);
        if let Some(keys) = keys {
            self.needs(Helper::SortByKey);
            let keys = self.looked_at(keys).method("to_vec", vec![]);
            return self.help(Helper::SortByKeys, vec![list, keys, order]);
        }

        let list = match list {
            Expr::BorrowMut(list) => *list,
            list => list,
        };
        match order {
            Expr::Name(_) => list.method("sort", vec![]),
            order => list.method("sort_by", vec![order]),
        }
    }

    /// The truth value that a slot always has, if the program says it.
    fn is_always(&self, slot: Slot) -> Option<bool> {
        self.body.lines.iter().find_map(|line| made_so(line, slot))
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

/// Whether comparing two of these runs no line of the program.
fn is_quiet(item: &Type) -> bool {
    !item.has(&|ty| {
        matches!(ty, Type::Class(..) | Type::Enum(_) | Type::Any(..) | Type::Param(_))
            || matches!(ty, Type::Rust(_) | Type::Function(_) | Type::Broken)
    })
}

/// The truth value that a line, or one below it, gives a slot.
fn made_so(line: &Line, slot: Slot) -> Option<bool> {
    match &line.step {
        Step::Make { into, what: Make::Bool(is_so) } if *into == slot => Some(*is_so),
        step => step.below().into_iter().flatten().find_map(|line| made_so(line, slot)),
    }
}

/// A bound of a slice, as a runtime option.
fn optional(value: Option<Expr>) -> Expr {
    value.map_or_else(|| Expr::name("None"), |one| Expr::call("Some", one))
}
