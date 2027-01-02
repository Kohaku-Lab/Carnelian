//! What one line does with each slot that it names, by the contract of what it does.
//! `operations`: those of the language; `crates`: calls into a crate; `items`: what is opened, fresh or given.

mod crates;
mod items;
mod operations;

pub use items::alone;
use items::given;
pub use operations::operation;

use crate::contracts::{Contract, Gives, Runs, Use};
use crate::homes::{is_behind, Reach};
use crate::imports::Shape;
use crate::program::Comparison;
use crate::steps::{Body, Does, Kind, Link, Make, Slot, Step, Way};
use crate::types::{is_of_project, Type};

/// What a line wants from a slot.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Want {
    Use(Use),
    /// The pointer to the object, because somebody may want one of his own.
    Pointer,
    /// The same thing under the name of this slot.
    Name(Slot),
}

/// How the slots that a line fills are had.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum From {
    /// Something that nobody else has.
    New,
    /// One of the pointers to something that others may have.
    Anyone,
    /// The very thing in another slot.
    Same(Slot),
    /// What stands in these, or a stretch of it.
    Inside(Vec<Slot>),
    /// A value which itself holds references into these slots.
    Holding(Vec<Slot>),
}

/// A line, as far as it matters for how things are had.
#[derive(Clone, Debug, Default)]
pub struct Uses {
    /// In the order in which the step names them.
    pub wants: Vec<(Slot, Want)>,
    /// The slots that get a value here.
    pub fills: Vec<(Slot, From)>,
    /// A mutable reference returned by Rust, used directly by the next call.
    pub changed_part: Option<Slot>,
    /// The methods of the program that may run meanwhile.
    pub runs: Vec<Runs>,
}

impl Uses {
    /// The source of a constructor result when the class definition is available.
    pub(super) fn within(body: &Body, step: &Step, reach: &Reach) -> Self {
        let mut usage = Self::of(body, step);
        let does = match step {
            Step::Call { does, into: Some(_), .. } | Step::Try { does, into: Some(_), .. } => does,
            _ => return usage,
        };
        if let Does::Function { name, .. } = does.itself() {
            if reach.makers.contains(name) {
                usage.fills[0].1 = From::New;
            }
        }
        usage
    }

    /// What a step does with the slots of a function.
    pub fn of(body: &Body, step: &Step) -> Self {
        let mut uses = Self::default();

        match step {
            Step::Make { into, what } => uses.make(body, *into, what),

            Step::Name { into, place } if place.path.is_empty() => uses.names(*into, place.root),
            Step::Name { into, place } if body.slots[*into].sequence_of.is_some() => {
                let from = uses.by_contract(&Contract::sequence(), &[place.root]);
                uses.fills.push((*into, from));
            }

            Step::Name { into, place } => {
                if place.getter(body).is_some() {
                    uses.look(place.root);
                    uses.fills.push((*into, From::Anyone));
                } else {
                    uses.look(place.root);
                    uses.links(&place.path);
                    uses.fills.push((*into, From::Inside(vec![place.root])));
                }
            }

            Step::Put { place, from } => {
                if place.path.is_empty() {
                    uses.names(place.root, *from);
                } else {
                    uses.wants.push((*from, Want::Use(Use::Keep)));
                    uses.wants.push((place.root, Want::Use(Use::Change)));
                    match place.path.as_slice() {
                        [Link::Key(key)] => uses.wants.push((*key, Want::Use(Use::Keep))),
                        path => uses.links(path),
                    }
                }
            }

            Step::Call { into, does, args } => uses.call(body, *into, does, args),
            Step::Try { into, does, args, error, .. } => {
                uses.call(body, *into, does, args);
                uses.fills.push((*error, From::New));
            }

            _ => uses.others(body, step),
        }

        items::take_fresh(body, &mut uses.wants);
        uses
    }

    /// A step with lines below it, or one that goes away.
    fn others(&mut self, body: &Body, step: &Step) {
        match step {
            Step::Batch { input, params, into, .. } => {
                self.wants.push((*input, Want::Use(Use::Take)));
                self.fills.extend(params.iter().map(|&i| (i, From::New)));
                self.fills.push((*into, From::New));
            }
            Step::Suspend(item) => self.wants.push((*item, Want::Use(Use::Keep))),
            Step::Choose { on, .. } => self.look(*on),

            Step::Open { on, parts, .. } => self.opened_item(body, *on, parts),
            Step::Catch { handlers, .. } => {
                self.fills.extend(handlers.iter().map(|one| (one.into, From::New)));
            }

            Step::Leave { to, with } => {
                let want = if *to == Way::Stop { Use::Look } else { Use::Keep };
                self.wants.extend(with.iter().map(|slot| (*slot, Want::Use(want))));
            }

            Step::Rust(lines) => {
                let named = |name: &String| lines.iter().any(|line| line.text.contains(name));
                let slots = body.slots.iter().enumerate();
                let slots = slots.filter(|(_, kept)| kept.name.as_ref().is_some_and(named));
                self.wants.extend(slots.map(|(slot, _)| (slot, Want::Pointer)));
            }
            _ => {}
        }
    }

    /// Lets a slot be what is in another one.
    fn names(&mut self, into: Slot, from: Slot) {
        self.wants.push((from, Want::Name(into)));
        self.fills.push((into, From::Same(from)));
    }

    /// Only looks at a slot.
    fn look(&mut self, slot: Slot) {
        self.wants.push((slot, Want::Use(Use::Look)));
    }

    /// The numbers and the keys on the way to a place.
    fn links(&mut self, path: &[Link]) {
        for link in path {
            match link {
                Link::Item(at) => self.look(*at),
                Link::Key(key) => self.wants.push((*key, Want::Pointer)),
                _ => (),
            }
        }
    }

    /// Something new, which keeps what it is made of.
    fn make(&mut self, body: &Body, into: Slot, what: &Make) {
        if let Make::Some(part) = what {
            if is_behind(&body.slots[*part].ty) {
                return self.names(into, *part);
            }
        }

        let raw = matches!(what, Make::Variant { .. }) && body.slots[into].ty.foreign().is_some();
        let once = matches!(what, Make::Closure { once: true, .. });
        let how = if raw || once { Use::Take } else { Use::Keep };
        let how = if body.slots[into].kind == Kind::TextChoices { Use::Look } else { how };
        self.wants.extend(what.parts().into_iter().map(|part| (part, Want::Use(how))));

        let text = body.slots[into].ty == Type::Str;
        let from = match what {
            Make::Const { lazy: false, .. } if text => From::Inside(vec![]),
            Make::Const { .. } => From::Anyone,
            Make::Text(_) | Make::Written(_) | Make::Bytes(_) => From::Inside(Vec::new()),
            _ => From::New,
        };
        self.fills.push((into, from));
        if let Make::Closure { params, .. } = what {
            self.fills.extend(params.iter().map(|param| (*param, From::Anyone)));
        }
    }

    /// A call of anything.
    fn call(&mut self, body: &Body, into: Option<Slot>, does: &Does, args: &[Slot]) {
        let from = match does.itself() {
            Does::Function { changes, views, open, .. }
            | Does::Method { changes, views, open, .. }
            | Does::Static { changes, views, open, .. } => {
                let skip = usize::from(matches!(does.itself(), Does::Method { .. }));

                for (at, &arg) in args.iter().enumerate() {
                    let generic = at.checked_sub(skip).is_some_and(|i| open.contains(&i));
                    let data = body.slots[arg].kind == crate::steps::Kind::WorkerRecord;
                    let view = views.contains(&at) || data && at < skip;
                    self.wants.push((arg, given(body, arg, view, changes.contains(&at), generic)));
                }
                From::Anyone
            }

            Does::New { class, .. } if class != Type::TEMPLATE => {
                let how = if is_of_project(class) { Use::Take } else { Use::Keep };
                self.wants.extend(args.iter().map(|arg| (*arg, Want::Use(how))));
                From::New
            }

            Does::Value(changes) => self.callback(body, args, changes),

            Does::Crate(call) => {
                if matches!(call.gives, Shape::TypeMut(..)) {
                    self.changed_part = into;
                }
                self.of_crate(body, call, args)
            }

            Does::Compare(Comparison::Is | Comparison::IsNot) => {
                self.wants.extend(args.iter().map(|arg| (*arg, Want::Pointer)));
                From::New
            }
            Does::Contains if matches!(body.slots[args[1]].ty, Type::Class(..)) => {
                self.look(args[0]);
                self.wants.push((args[1], Want::Pointer));
                self.runs.extend([Runs::Equals, Runs::Hashes]);
                From::New
            }

            does => match operation(body, does, args, into) {
                Some(contract) => self.operation(body, does, args, &contract),
                None => {
                    args.iter().for_each(|arg| self.look(*arg));
                    From::Anyone
                }
            },
        };
        self.fills.extend(into.map(|into| (into, from)));
    }

    /// A function value, followed by the arguments it receives.
    fn callback(&mut self, body: &Body, args: &[Slot], changes: &[usize]) -> From {
        if let Type::Function(signature) = &body.slots[args[0]].ty {
            self.runs.extend(Contract::callback(signature).runs);
        }
        self.look(args[0]);

        for (i, &arg) in args.iter().enumerate().skip(1) {
            let want = if changes.contains(&i) {
                given(body, arg, false, true, false)
            } else {
                Want::Pointer
            };
            self.wants.push((arg, want));
        }
        From::Anyone
    }

    /// A call that the table has a row for.
    fn by_contract(&mut self, contract: &Contract, args: &[Slot]) -> From {
        self.runs.extend(contract.runs);
        for (at, &arg) in args.iter().enumerate() {
            let wants =
                if contract.rust.contains("{&") && contract.rust.contains(&format!("{{&{at}}}")) {
                    Want::Pointer
                } else {
                    Want::Use(contract.use_of(at))
                };
            self.wants.push((arg, wants));
        }

        let there = |all: &[usize]| all.iter().filter_map(|at| args.get(*at).copied()).collect();
        match contract.gives {
            Gives::Nothing | Gives::Value | Gives::Shared => From::New,
            // What comes out of something may still be somewhere else.
            Gives::Pointer => From::Anyone,
            Gives::New => From::New,

            Gives::Part(at) | Gives::Piece(at) => From::Inside(there(&[at])),
            Gives::PartOr(at) => From::Inside(there(&[0, at])),
            Gives::OneOf => From::Inside(args.to_vec()),
        }
    }
}
