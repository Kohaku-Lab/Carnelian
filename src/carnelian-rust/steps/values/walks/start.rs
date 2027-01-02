//! What is kept to go through something.

use crate::program::{Expr, ExprKind, Op, Source};
use crate::steps::values::walks::Walk;
use crate::steps::writer::Writer;
use crate::steps::{Does, Kind, Seen, Slot, Step};
use crate::types::Type;

impl Writer {
    /// Adds one to a number, or takes one away.
    pub(super) fn moves(&mut self, number: Slot, op: Op) {
        let one = self.int(1);
        let next = self.call(Does::Compute(op), vec![number, one], Type::Int);
        self.put(number, next);
    }

    /// Everything that is worked out before the first item.
    pub fn start<'a>(&mut self, source: &'a Source) -> Walk<'a> {
        match source {
            Source::List(of) if matches!(of.kind, ExprKind::Give(_)) => self.taken_list(of),
            Source::List(of) => {
                let list = self.value(of);
                let list = self.still(list);
                self.start_list(list, item_of(&of.ty), false)
            }

            Source::Chars(of) => self.letters(of, false),
            Source::Bytes(of, ty) => self.start_items(of, ty.clone()),
            Source::Set(_) | Source::Keys(_) | Source::Values(_) | Source::Items(_) => {
                self.start_entries(source, false)
            }

            Source::Range { .. } => self.start_range(source, false),
            Source::Reversed(of) => self.start_back(of),
            Source::Backward { list, count } => self.backward(list, count),
            Source::Enumerate { of, from } => self.numbered(of, from.as_ref()),

            Source::Zip(all, strict) => {
                let walks = all.iter().map(|one| self.start(one)).collect();
                let flag = strict.as_ref().map(|value| {
                    let slot = self.value(value);
                    self.still(slot)
                });
                Walk::Beside(walks, flag)
            }

            Source::Applied(made) => {
                let of = Box::new(self.start(&made.each.source));
                Walk::Applied { each: &made.each, of, element: &made.element }
            }

            Source::Iter { of, ty, fails } => {
                let from = self.value(of);
                let walk = self.slot(of.ty.clone());
                self.name(walk, from);
                self.slots[walk].kind = Kind::Walk;
                Walk::Next { walk, item: ty.clone(), shape: None, fails: fails.as_ref() }
            }

            Source::Rust { of, ty, fails, item } => {
                let walk = self.cursor(of);
                self.slots[walk].kind = Kind::Walk;
                Walk::Next { walk, item: ty.clone(), shape: Some(item), fails: fails.as_ref() }
            }
        }
    }

    /// A source that gives up its contents becomes a consuming iterator.
    fn cursor(&mut self, of: &Expr) -> Slot {
        let slot = self.value(of);
        if !matches!(of.kind, ExprKind::Give(_)) {
            return slot;
        }
        let from = self.hands_over(slot);
        self.call(Does::Walk, vec![from], Type::None)
    }

    /// A list consumed by its cursor gives each item in the representation the list stored.
    fn taken_list<'a>(&mut self, of: &Expr) -> Walk<'a> {
        let walk = self.cursor(of);
        self.slots[walk].kind = Kind::Walk;
        let item = match &of.ty {
            Type::List(item) => (**item).clone(),
            _ => unreachable!("a list cursor needs a list"),
        };
        Walk::Next { shape: None, walk, item, fails: None }
    }

    /// A list with a reverse cursor fixed when the source was acquired.
    fn backward<'a>(&mut self, list: &Expr, count: &Expr) -> Walk<'a> {
        let item = item_of(&list.ty);
        let list = self.value(list);
        let at = self.changing(Type::Int);
        self.value_into(at, count);
        Walk::List { list, at, item, is_back: true }
    }

    /// A source paired with successive integers.
    fn numbered<'a>(&mut self, source: &'a Source, from: Option<&Expr>) -> Walk<'a> {
        let of = Box::new(self.start(source));
        let from = match from {
            Some(from) => self.value(from),
            None => self.int(0),
        };
        if self.slots[from].ty != Type::Int {
            return Walk::Numbered { of, number: self.numbers(vec![from], false) };
        }
        let number = self.changing(Type::Int);
        self.name(number, from);
        Walk::Numbered { of, number }
    }

    /// The number paired with this element. An empty source never asks for a number.
    pub(super) fn next_number(&mut self, number: Slot, end: crate::steps::Way) -> Slot {
        let ty = self.slots[number].ty.clone();
        if ty != Type::Int {
            let next = (Does::Next { item: None, fails: false }, vec![number]);
            return self.next_of_walk(next, &ty, None, end);
        }
        let here = self.slot(Type::Int);
        self.name(here, number);
        self.moves(number, Op::Add);
        here
    }

    /// A list or a range from its last item to its first.
    fn start_back<'a>(&mut self, of: &'a Source) -> Walk<'a> {
        match of {
            Source::Range { .. } => return self.start_range(of, true),
            Source::Chars(text) => return self.letters(text, true),
            Source::Keys(_) | Source::Values(_) | Source::Items(_) => {
                return self.start_entries(of, true)
            }
            _ => (),
        }

        match self.start(of) {
            Walk::List { list, item, .. } => self.start_list(list, item, true),
            other => {
                self.misses("reversed of this");
                other
            }
        }
    }

    /// A list from its first item on, or from its last one back.
    fn start_list<'a>(&mut self, list: Slot, item: Type, is_back: bool) -> Walk<'a> {
        let from = match is_back {
            true => self.call(Does::Count, vec![list], Type::Int),
            false => self.int(0),
        };
        let at = self.changing(Type::Int);
        self.name(at, from);
        Walk::List { list, at, item, is_back }
    }

    /// The entries of a dict or a set, as it is at each step.
    fn start_entries<'a>(&mut self, source: &Source, back: bool) -> Walk<'a> {
        let (of, seen, item) = match source {
            Source::Set(of) => (of, Seen::Keys, item_of(&of.ty)),
            Source::Keys(of) => (of, Seen::Keys, entry_of(&of.ty).0),
            Source::Values(of) => (of, Seen::Values, entry_of(&of.ty).1),
            Source::Items(of) => {
                let (key, value) = entry_of(&of.ty);
                (of, Seen::Pairs, Type::Tuple(vec![key, value]))
            }
            _ => unreachable!("only a dict or a set has entries"),
        };

        let of = self.value(of);
        let of = self.still(of);
        let walk = self.slot_of(Type::Int, Kind::Walk, true);
        let does = if back { Does::WalkBack } else { Does::Walk };
        self.push(Step::Call { into: Some(walk), does, args: vec![of] });
        Walk::Entries { of, walk, seen, item }
    }

    /// One cursor over the original text, even if its name changes during the walk.
    fn letters<'a>(&mut self, text: &Expr, back: bool) -> Walk<'a> {
        let slot = self.value(text);
        let of = self.still(slot);
        let walk = self.slot_of(Type::Str, Kind::Walk, true);
        let does = if back { Does::WalkBack } else { Does::Walk };
        self.push(Step::Call { into: Some(walk), does, args: vec![of] });
        Walk::Next { walk, item: Type::Str, shape: None, fails: None }
    }

    /// What is in something that never changes.
    fn start_items<'a>(&mut self, of: &Expr, item: Type) -> Walk<'a> {
        let of = self.value(of);
        let ty = Type::List(Box::new(item.clone()));
        let list = self.call(Does::Items, vec![of], ty);
        self.start_list(list, item, false)
    }

    /// The numbers from one to another.
    pub(super) fn numbers(&mut self, args: Vec<Slot>, is_back: bool) -> Slot {
        let walk = self.slot_of(self.slots[args[0]].ty.clone(), Kind::Walk, true);
        let (into, does) = (Some(walk), Does::Range { is_back });
        self.push(Step::Call { into, does, args });
        walk
    }

    /// `range(from, to, step)`.
    fn start_range<'a>(&mut self, range: &Source, is_back: bool) -> Walk<'a> {
        let Source::Range { from, to, step } = range else {
            unreachable!("only a range has a step");
        };

        let from = from.as_ref().map(|from| self.value(from));
        let item = to.ty.clone();
        let to = self.value(to);
        let from = from.unwrap_or_else(|| self.int(0));
        let mut ends = vec![from, to];
        if let Some(step) = step {
            ends.push(self.value(step));
        }
        Walk::Next { walk: self.numbers(ends, is_back), item, shape: None, fails: None }
    }
}

/// The type of what is in a list or a set.
fn item_of(ty: &Type) -> Type {
    match ty {
        Type::List(item) | Type::Set(item) => (**item).clone(),
        _ => Type::None,
    }
}

/// The types of the keys and the values of a dict.
pub(super) fn entry_of(ty: &Type) -> (Type, Type) {
    match ty {
        Type::Dict(key, value) => ((**key).clone(), (**value).clone()),
        _ => (Type::None, Type::None),
    }
}
