//! What one line does with each slot that it names, by the contract of what it does.

use crate::contracts::{of_function, of_method, of_operator, Contract, Gives, Runs, Use};
use crate::program::RustCall;
use crate::steps::{Body, Does, Link, Make, Slot, Step, Way};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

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
}

/// A line, as far as it matters for how things are had.
#[derive(Clone, Debug, Default)]
pub struct Uses {
    /// In the order in which the step names them.
    pub wants: Vec<(Slot, Want)>,
    /// The slots that get a value here.
    pub fills: Vec<(Slot, From)>,
    /// The methods of the program that may run meanwhile.
    pub runs: Vec<Runs>,
}

impl Uses {
    /// What a step does with the slots of a function.
    pub fn of(body: &Body, step: &Step) -> Self {
        let mut uses = Self::default();

        match step {
            Step::Make { into, what } => uses.make(*into, what),
            Step::Name { into, place } => {
                if place.path.is_empty() {
                    uses.names(*into, place.root);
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
        uses
    }

    /// A step with lines below it, or one that goes away.
    fn others(&mut self, body: &Body, step: &Step) {
        match step {
            Step::Choose { on, .. } => self.look(*on),
            Step::Open { on, parts, .. } => {
                self.look(*on);
                let parts = parts.iter().flatten();
                self.fills.extend(parts.map(|part| (*part, From::Inside(vec![*on]))));
            }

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
            if let Link::Item(at) | Link::Key(at) = link {
                self.look(*at);
            }
        }
    }

    /// Something new, which keeps what it is made of.
    fn make(&mut self, into: Slot, what: &Make) {
        let parts = what.parts().into_iter();
        self.wants.extend(parts.map(|part| (part, Want::Use(Use::Keep))));

        let from = match what {
            Make::Const { .. } => From::Anyone,
            // It stands in the program for good, and everybody only looks at it there.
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
        let ty = |slot: Slot| &body.slots[slot].ty;
        let from = match does.itself() {
            Does::Function { changes, views, .. }
            | Does::Method { changes, views, .. }
            | Does::Static { changes, views, .. } => {
                for (at, &arg) in args.iter().enumerate() {
                    self.wants.push((arg, given(body, arg, views.contains(&at), changes, at)));
                }
                From::Anyone
            }

            Does::New { .. } => {
                self.wants.extend(args.iter().map(|arg| (*arg, Want::Use(Use::Keep))));
                From::New
            }
            Does::Value => {
                self.runs.push(Runs::Calls);
                self.look(args[0]);
                self.wants.extend(args[1..].iter().map(|arg| (*arg, Want::Pointer)));
                From::Anyone
            }

            Does::Crate(call) => self.of_crate(body, call, args),

            // A value of another type is another one, and an object is the same as before.
            Does::As if ty(args[0]).can_change() => {
                self.look(args[0]);
                From::Inside(vec![args[0]])
            }

            does => match contract(does, args, into, &ty) {
                Some(contract) => self.by_contract(&contract, args),
                None => {
                    args.iter().for_each(|arg| self.look(*arg));
                    From::Anyone
                }
            },
        };
        self.fills.extend(into.map(|into| (into, from)));
    }

    /// A call of a crate, which borrows what it gets and may call the functions among that.
    fn of_crate(&mut self, body: &Body, call: &RustCall, args: &[Slot]) -> From {
        let ty = |slot: Slot| &body.slots[slot].ty;
        let has_of = usize::from(call.of.is_some());
        let changed = |at: usize| match call.of.iter().chain(&call.args).nth(at) {
            Some(value) => matches!(value.kind, crate::program::ExprKind::Lend(_)),
            None => false,
        };

        for (at, &arg) in args.iter().enumerate() {
            let is_function = matches!(ty(arg), Type::Function(_)) && at >= has_of;
            self.runs.extend(is_function.then_some(Runs::Calls));
            let want = if changed(at) { Use::Change } else { Use::Look };
            self.wants.push((arg, Want::Use(want)));
        }
        match call.looks_into.is_empty() && !call.lends_items() {
            true => From::Anyone,
            false => From::Inside(args.to_vec()),
        }
    }

    /// A call that the table has a row for.
    fn by_contract(&mut self, contract: &Contract, args: &[Slot]) -> From {
        self.runs.extend(contract.runs);
        for (at, &arg) in args.iter().enumerate() {
            self.wants.push((arg, Want::Use(contract.use_of(at))));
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

/// What a function of the program wants from an argument, by its first line.
fn given(body: &Body, arg: Slot, is_view: bool, changes: &[usize], at: usize) -> Want {
    match (is_view, changes.contains(&at)) {
        (true, true) => Want::Use(Use::Change),
        (true, false) => Want::Use(Use::Look),
        _ if body.slots[arg].is_own => Want::Use(Use::Take),
        _ => Want::Pointer,
    }
}

/// The row for one of the operations of the language, by the slots of a function.
pub fn operation(body: &Body, does: &Does, args: &[Slot], into: Option<Slot>) -> Option<Contract> {
    contract(does, args, into, &|slot| &body.slots[slot].ty)
}

/// The row for one of the operations of the language, or `None` for one that only looks.
fn contract<'a>(
    does: &Does,
    args: &[Slot],
    into: Option<Slot>,
    ty: &dyn Fn(Slot) -> &'a Type,
) -> Option<Contract> {
    let first = args.first().map(|arg| ty(*arg).bare());
    let list = |method: Method| first.and_then(|of| of_method(method, of, args.len() - 1));
    let changes = |uses: &[Use]| Contract::change("").uses(uses);
    let only = |uses: &[Use], gives: Gives| Contract::of("").uses(uses).gives(gives);

    Some(match does {
        Does::Builtin(function) => of_function(*function, first.unwrap_or(&Type::None)),
        Does::Part(method) => list(*method)?,
        Does::Compute(op) => {
            of_operator(*op, first?, into.map_or(&Type::None, |into| ty(into).bare()))?
        }

        Does::Compare(_) => Contract::of("").runs(&[Runs::Equals, Runs::Orders]),
        Does::Contains => Contract::of("").runs(&[Runs::Equals, Runs::Hashes]),
        Does::Truth => of_function(Function::Bool, first?),
        Does::HashOwn => Contract::of(""),
        Does::Format(_) | Does::Says => Contract::of("").runs(&[Runs::Shows]),

        Does::Join | Does::Repeat | Does::Slice { .. } | Does::Items => {
            only(&[Use::Look], Gives::Shared)
        }
        Does::Options(_) => only(&[Use::Look], Gives::Shared),
        Does::As => only(&[Use::Keep], Gives::Value),
        Does::Because => only(&[Use::Keep], Gives::Value),
        Does::HandsOver => only(&[Use::Take], Gives::New),
        Does::Holds | Does::HoldsLent => only(&[Use::Keep], Gives::New),
        Does::Looks(true) => only(&[Use::Change], Gives::Part(0)),
        Does::Looks(false) => only(&[Use::Look], Gives::Part(0)),

        Does::Delete | Does::DeleteSlice { .. } | Does::Swap => changes(&[Use::Change, Use::Look]),
        Does::PutSlice { .. } => changes(&[Use::Change, Use::Look]),
        Does::Order { .. } => {
            list(Method::Sort).unwrap_or_else(|| changes(&[Use::Change, Use::Look]))
        }
        // What comes next is in what it goes through, too.
        Does::Next { .. } | Does::Entry(_) => only(&[Use::Change, Use::Look], Gives::Pointer),
        Does::Walk => only(&[Use::Look], Gives::New),
        _ => return None,
    })
}
