//! Going through something: what is kept for it, and how it comes to the next item.

use crate::program::{Comparison, Each, Expr, Failing, Op, Source};
use crate::steps::writer::Writer;
use crate::steps::{Does, Kind, Link, Place, Seen, Shape, Slot, Step, Way};
use crate::types::Type;

/// Something that is gone through, and where it is.
enum Walk<'a> {
    /// A list as it is at each step, and the number of the item that is next.
    List {
        list: Slot,
        at: Slot,
        item: Type,
        is_back: bool,
    },
    /// Something that gives the next item itself.
    Next {
        walk: Slot,
        item: Type,
        fails: Option<&'a Failing>,
    },
    Numbered {
        of: Box<Walk<'a>>,
        number: Slot,
    },
    Beside(Vec<Walk<'a>>),
    Applied {
        each: &'a Each,
        of: Box<Walk<'a>>,
        element: &'a Expr,
    },
}

/// An item: a slot, or one for each part.
pub enum Got {
    One(Slot),
    Several(Vec<Got>),
}

impl Writer {
    /// Does `inner` for each item that the conditions let through. It gets the number of the loop.
    pub fn each(&mut self, each: &Each, inner: &mut dyn FnMut(&mut Writer, usize)) {
        let walk = self.start(&each.source);
        let way = self.way();

        let body = self.block(|writer| {
            writer.comes_to(each, &walk, way, Way::Behind(way));
            match &each.next {
                Some(next) => writer.each(next, inner),
                None => inner(writer, way),
            }
        });
        self.push(Step::Loop { way, body });
    }

    /// Gives the names to the next item that the conditions let through. Behind the last it goes `end`.
    fn comes_to(&mut self, each: &Each, walk: &Walk<'_>, way: usize, end: Way) {
        let got = self.next(walk, end);
        match (each.slots.as_slice(), got) {
            ([one], got) => self.bind(one, got),
            (several, got) => self.bind_parts(several, got),
        }

        for condition in &each.conditions {
            let on = self.value(condition);
            self.unless(on, Way::Again(way));
        }
    }

    /// Everything that is worked out before the first item.
    fn start<'a>(&mut self, source: &'a Source) -> Walk<'a> {
        match source {
            Source::List(of) => {
                let list = self.value(of);
                self.start_list(list, item_of(&of.ty), false)
            }
            Source::Chars(of) => self.start_items(of, Seen::Items, Type::Str),
            Source::Set(of) => self.start_items(of, Seen::Items, item_of(&of.ty)),
            Source::Bytes(of) => self.start_items(of, Seen::Items, Type::Int),

            Source::Keys(of) => self.start_items(of, Seen::Keys, entry_of(&of.ty).0),
            Source::Values(of) => self.start_items(of, Seen::Values, entry_of(&of.ty).1),
            Source::Items(of) => {
                let (key, value) = entry_of(&of.ty);
                self.start_items(of, Seen::Pairs, Type::Tuple(vec![key, value]))
            }

            Source::Range { .. } => self.start_range(source, false),

            Source::Reversed(of) => self.start_back(of),
            Source::Enumerate { of, from } => {
                let of = Box::new(self.start(of));
                let from = match from {
                    Some(from) => self.value(from),
                    None => self.int(0),
                };
                let number = self.changing(Type::Int);
                self.name(number, from);
                Walk::Numbered { of, number }
            }

            Source::Zip(all) => Walk::Beside(all.iter().map(|one| self.start(one)).collect()),
            Source::Applied(made) => {
                let of = Box::new(self.start(&made.each.source));
                Walk::Applied { each: &made.each, of, element: &made.element }
            }
            Source::Rust { of, fails, .. } => {
                let walk = self.value(of);
                Walk::Next { walk, item: Type::Str, fails: fails.as_ref() }
            }
        }
    }

    /// A list or a range from its last item to its first.
    fn start_back<'a>(&mut self, of: &'a Source) -> Walk<'a> {
        if let Source::Range { .. } = of {
            return self.start_range(of, true);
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

    /// What is in something when the walk begins.
    fn start_items<'a>(&mut self, of: &Expr, seen: Seen, item: Type) -> Walk<'a> {
        let of = self.value(of);
        let ty = Type::List(Box::new(item.clone()));
        let list = self.call(Does::Items(seen), vec![of], ty);
        self.start_list(list, item, false)
    }

    /// `range(from, to, step)`.
    fn start_range<'a>(&mut self, range: &Source, is_back: bool) -> Walk<'a> {
        let Source::Range { from, to, step } = range else {
            unreachable!("only a range has a step");
        };

        let from = from.as_ref().map(|from| self.value(from));
        let to = self.value(to);
        let from = from.unwrap_or_else(|| self.int(0));
        let step = match step {
            Some(step) => self.value(step),
            None => self.int(1),
        };
        Walk::Next { walk: self.numbers([from, to, step], is_back), item: Type::Int, fails: None }
    }

    /// The numbers from one to another.
    fn numbers(&mut self, ends: [Slot; 3], is_back: bool) -> Slot {
        let walk = self.slot_of(Type::Int, Kind::Walk, true);
        let (into, does) = (Some(walk), Does::Range { is_back });
        self.push(Step::Call { into, does, args: ends.to_vec() });
        walk
    }

    /// Does `inner` for the number of each item that a list has now.
    pub fn each_number(&mut self, list: Slot, inner: impl FnOnce(&mut Writer, Slot)) {
        let to = self.call(Does::Count, vec![list], Type::Int);
        let ends = [self.int(0), to, self.int(1)];
        let walk = self.numbers(ends, false);

        let way = self.way();
        let body = self.block(|writer| {
            let at = writer.next_of_walk(walk, &Type::Int, None, Way::Behind(way));
            inner(writer, at);
        });
        self.push(Step::Loop { way, body });
    }

    /// The next item. Behind the last one it goes `end`.
    fn next(&mut self, walk: &Walk<'_>, end: Way) -> Got {
        match walk {
            Walk::List { .. } => Got::One(self.next_of_list(walk, end)),
            Walk::Next { walk, item, fails } => {
                Got::One(self.next_of_walk(*walk, item, *fails, end))
            }
            Walk::Beside(all) => Got::Several(all.iter().map(|one| self.next(one, end)).collect()),

            Walk::Numbered { of, number } => {
                let got = self.next(of, end);
                let here = self.slot(Type::Int);
                self.name(here, *number);
                self.moves(*number, Op::Add);
                Got::Several(vec![Got::One(here), got])
            }

            // It goes on by itself to an item that the conditions let through.
            Walk::Applied { each, of, element } => {
                let into = self.slot(element.ty.clone());
                let way = self.way();

                let body = self.block(|writer| {
                    writer.comes_to(each, of, way, end);
                    writer.value_into(into, element);
                    writer.leave(Way::Behind(way), None);
                });
                self.push(Step::Loop { way, body });
                Got::One(into)
            }
        }
    }

    /// Adds one to a number, or takes one away.
    fn moves(&mut self, number: Slot, op: Op) {
        let one = self.int(1);
        let next = self.call(Does::Compute(op), vec![number, one], Type::Int);
        self.put(number, next);
    }

    /// The next item of a list, as long as the list has it.
    fn next_of_list(&mut self, walk: &Walk<'_>, end: Way) -> Slot {
        let Walk::List { list, at, item, is_back } = walk else {
            unreachable!("only a list is gone through by numbers");
        };
        if *is_back {
            let none = self.int(0);
            let is_there = self.compared(Comparison::Greater, *at, none);
            self.unless(is_there, end);
            self.moves(*at, Op::Subtract);
        }

        let count = self.call(Does::Count, vec![*list], Type::Int);
        let is_there = self.compared(Comparison::Less, *at, count);
        self.unless(is_there, end);

        let into = self.slot(item.clone());
        let place = Place { root: *list, path: vec![Link::Item(*at)] };
        self.push(Step::Name { into, place });
        if !is_back {
            self.moves(*at, Op::Add);
        }
        into
    }

    /// What something that gives its items itself gives next.
    fn next_of_walk(&mut self, walk: Slot, ty: &Type, fails: Option<&Failing>, end: Way) -> Slot {
        let maybe = self.slot(Type::Maybe(Box::new(ty.clone())));
        let (into, args) = (Some(maybe), vec![walk]);
        match fails {
            None => self.push(Step::Call { into, does: Does::Next, args }),
            Some(one) => {
                let errors = std::slice::from_ref(&one.error);
                self.tries(into, (Does::Next, args), errors, &one.how, one.exit);
            }
        }

        let item = self.slot(ty.clone());
        let no = self.block(|writer| writer.leave(end, None));
        self.push(Step::Open { on: maybe, shape: Shape::Some, parts: vec![Some(item)], no });
        item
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
fn entry_of(ty: &Type) -> (Type, Type) {
    match ty {
        Type::Dict(key, value) => ((**key).clone(), (**value).clone()),
        _ => (Type::None, Type::None),
    }
}
