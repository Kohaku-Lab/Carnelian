//! Going through something: what is kept (`start`), the way to the next item, and the end (`release`).

mod release;
mod start;

use crate::program::{Comparison, Each, Expr, Failing, Op};
use crate::steps::below::goes_to;
use crate::steps::values::walks::start::entry_of;
use crate::steps::writer::Writer;
use crate::steps::{Does, Kind, Line, Link, Place, Seen, Shape, Slot, Step, Way};
use crate::types::Type;

/// Something that is gone through, and where it is.
pub enum Walk<'a> {
    /// A list as it is at each step, and the number of the item that is next.
    List {
        list: Slot,
        at: Slot,
        item: Type,
        is_back: bool,
    },
    /// The entries of a dict or a set. A key with its value is two things for the names.
    Entries {
        of: Slot,
        walk: Slot,
        seen: Seen,
        item: Type,
    },
    /// Something that gives the next item itself.
    Next {
        shape: Option<&'a crate::imports::Shape>,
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

impl Walk<'_> {
    /// Whether this slot only says where the next round will start.
    fn for_next(&self, slot: Slot) -> bool {
        match self {
            Walk::List { at, is_back, .. } => !is_back && *at == slot,
            Walk::Numbered { of, number } => *number == slot || of.for_next(slot),
            Walk::Beside(all) => all.iter().any(|one| one.for_next(slot)),
            Walk::Entries { .. } | Walk::Next { .. } | Walk::Applied { .. } => false,
        }
    }
}

/// An item: a slot, or one for each part.
pub enum Got {
    One(Slot),
    Several(Vec<Got>),
}

impl Got {
    /// The slots in it, from the first to the last.
    fn leaves(self) -> Vec<Slot> {
        match self {
            Got::One(slot) => vec![slot],
            Got::Several(parts) => parts.into_iter().flat_map(Got::leaves).collect(),
        }
    }

    /// How many slots are in it.
    fn count(&self) -> usize {
        match self {
            Got::One(_) => 1,
            Got::Several(parts) => parts.iter().map(Got::count).sum(),
        }
    }
}

impl Writer {
    /// Does `inner` for each item that the conditions let through. It gets the number of the loop.
    pub fn each(&mut self, each: &Each, inner: &mut dyn FnMut(&mut Writer, usize)) {
        let mut body = self.block(|writer| writer.go_through(each, inner));
        let loan = |l: &Line| matches!(&l.step, Step::Call { does: Does::Looks(_), .. });
        let has_loan = release::borrowed_iterator(&each.source) || body.iter().any(loan);

        if !has_loan {
            for line in body {
                let span = std::mem::replace(&mut self.span, line.span);
                self.push(line.step);
                self.span = span;
            }
            return;
        }

        let way = self.way();
        let step = Step::Leave { to: Way::Behind(way), with: None };
        body.push(Line { number: 0, step, span: self.span });
        self.push(Step::Scope { way, body, closes: Vec::new() });
    }

    /// The iterator and the loop that asks it for each item.
    fn go_through(&mut self, each: &Each, inner: &mut dyn FnMut(&mut Writer, usize)) {
        let walk = self.start(&each.source);
        let cleanup = self.releases(&walk);
        self.closing += cleanup.len();
        let way = self.way();

        let mut body = self.block(|writer| {
            writer.comes_to(each, &walk, way, Way::Behind(way));
            match &each.next {
                Some(next) => writer.each(next, inner),
                None => inner(writer, way),
            }
        });

        if crate::steps::ends(&body) && !goes_to(&body, Way::Again(way)) {
            body.retain(
                |line| !matches!(&line.step, Step::Put { place, .. } if walk.for_next(place.root)),
            );
        }
        self.closing -= cleanup.len();
        self.walk_scope(&each.source, Step::Loop { way, body }, cleanup);
    }

    /// Gives the names to the next item that the conditions let through. Behind the last it goes `end`.
    fn comes_to(&mut self, each: &Each, walk: &Walk<'_>, way: usize, end: Way) {
        let got = self.next(walk, end);
        match (each.slots.as_slice(), got) {
            ([one], got) => self.bind(one, got),
            // There is a name for each thing that is gone through, however they are put together.
            (several, got) if got.count() == several.len() => {
                let leaves = got.leaves().into_iter().map(Got::One);
                several.iter().zip(leaves).for_each(|(one, leaf)| self.bind(one, leaf));
            }
            (several, got) => self.bind_parts(several, got),
        }

        for condition in &each.conditions {
            let on = self.value(condition);
            self.unless(on, Way::Again(way));
        }
    }

    /// The numbers from one to another.
    fn numbers(&mut self, args: Vec<Slot>, is_back: bool) -> Slot {
        let walk = self.slot_of(Type::Int, Kind::Walk, true);
        let (into, does) = (Some(walk), Does::Range { is_back });
        self.push(Step::Call { into, does, args });
        walk
    }

    /// Does `inner` for the number of each item that a list has now.
    pub fn each_number(&mut self, list: Slot, inner: impl FnOnce(&mut Writer, Slot)) {
        let to = self.call(Does::Count, vec![list], Type::Int);
        let ends = vec![self.int(0), to, self.int(1)];
        let walk = self.numbers(ends, false);

        let way = self.way();
        let body = self.block(|writer| {
            let next = (Does::Next { item: None, fails: false }, vec![walk]);
            let at = writer.next_of_walk(next, &Type::Int, None, Way::Behind(way));
            inner(writer, at);
        });
        self.push(Step::Loop { way, body });
    }

    /// The next entry of a dict or a set. Behind the last one it goes `end`.
    fn next_entry(&mut self, (of, walk): (Slot, Slot), seen: Seen, item: &Type, end: Way) -> Got {
        // What stands right in a dict stays there, and gets a name by its key.
        let lent = self.cells && self.slots[of].is_view;
        if seen != Seen::Keys && (self.slots[of].ty.has_own_parts() || lent) {
            let (key, value) = entry_of(&self.slots[of].ty);
            let next = (Does::Entry(Seen::Keys), vec![walk, of]);
            let key = self.next_of_walk(next, &key, None, end);

            let into = self.slot(value.held().clone());
            let place = Place { root: of, path: vec![Link::Key(key)] };
            self.push(Step::Name { into, place });
            return match seen {
                Seen::Pairs => Got::Several(vec![Got::One(key), Got::One(into)]),
                _ => Got::One(into),
            };
        }

        let next = (Does::Entry(seen), vec![walk, of]);
        let pair = self.next_of_walk(next, item, None, end);
        let (Seen::Pairs, Type::Tuple(types)) = (seen, item) else { return Got::One(pair) };

        let part = |(at, ty): (usize, &Type)| Got::One(self.part(pair, Link::Part(at), ty.clone()));
        Got::Several(types.iter().enumerate().map(part).collect())
    }

    /// The next item. Behind the last one it goes `end`.
    fn next(&mut self, walk: &Walk<'_>, end: Way) -> Got {
        match walk {
            Walk::List { .. } => Got::One(self.next_of_list(walk, end)),
            Walk::Next { walk, item, fails, shape } => {
                let does =
                    Does::Next { item: shape.cloned().map(Box::new), fails: fails.is_some() };
                let next = (does, vec![*walk]);
                Got::One(self.next_of_walk(next, item, *fails, end))
            }

            Walk::Entries { of, walk, seen, item } => {
                self.next_entry((*of, *walk), *seen, item, end)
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
    fn next_of_walk(
        &mut self,
        (does, args): (Does, Vec<Slot>),
        ty: &Type,
        fails: Option<&Failing>,
        end: Way,
    ) -> Slot {
        let owned = matches!(ty, Type::Own(_));
        let ty = ty.held();
        let maybe = self.slot(Type::Maybe(Box::new(ty.clone())));
        self.slots[maybe].is_own = owned;

        let into = Some(maybe);
        match fails {
            None => self.push(Step::Call { into, does, args }),
            Some(one) => {
                self.tries(into, (does, args), &one.errors, &one.how, one.exit);
            }
        }

        let item = self.slot(ty.clone());
        let part = if owned { self.own_slot(ty.clone()) } else { item };
        let no = self.block(|writer| writer.leave(end, None));
        self.push(Step::Open { on: maybe, shape: Shape::Some, parts: vec![Some(part)], no });
        if owned {
            self.holds(part, item);
        }
        item
    }
}
