//! Which objects somebody has after a step, as objects of their own.

use crate::contracts::{Iteration, Use};
use crate::homes::choosing::operation;
use crate::steps::{Body, Does, Kind, Link, Seen, Slot, Step, Way};
use crate::types::builtins::Method;
use crate::types::Type;

/// The slots whose objects somebody has after this step. `stays` says which arguments of a function of the
/// program are only lent to it.
pub fn held(body: &Body, step: &Step, stays: &dyn Fn(&Does, usize) -> bool) -> Vec<Slot> {
    match step {
        Step::Name { into, .. } if body.slots[*into].kind == Kind::Walk => vec![],
        Step::Name { place, .. } if place.path.is_empty() => vec![place.root],
        Step::Put { place, from } => {
            let key = place.path.last().and_then(|link| match link {
                Link::Key(key) => Some(*key),
                _ => None,
            });
            std::iter::once(*from).chain(key).collect()
        }

        Step::Suspend(item) => vec![*item],
        Step::Leave { to: Way::Caller, with } => with.iter().copied().collect(),
        Step::Make { what, .. } => what.parts(),
        Step::Call { into, does, args } | Step::Try { into, does, args, .. } => {
            let keeps = keeps(body, (*into, does.itself(), args), stays);
            (0..args.len()).filter(|at| keeps(*at)).map(|at| args[at]).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether somebody has the argument at a place after the call, or the call gives that very object.
fn keeps<'a>(
    body: &'a Body,
    (into, does, args): (Option<Slot>, &'a Does, &'a [Slot]),
    stays: &'a dyn Fn(&Does, usize) -> bool,
) -> impl Fn(usize) -> bool + 'a {
    let row = operation(body, does, args, into);

    move |at| match (does, &row) {
        (Does::Static { by_object: true, .. }, _) if at + 1 == args.len() => false,
        (Does::Function { .. } | Does::Method { .. } | Does::Static { .. }, _) => !stays(does, at),
        (Does::New { .. }, _) | (Does::Value(_), None) => true,
        (Does::Iterate(action), _) if at == 0 => *action == Iteration::Widen,
        (_, Some(row)) => matches!(row.use_of(at), Use::Keep | Use::Take),
        // What a crate does with it stands in the call.
        (_, None) => false,
    }
}

/// Whether a call would have the things of a list in two places, where each stands in one alone.
pub fn doubles(
    body: &Body,
    guests: &[bool],
    takes: &dyn Fn(&str, usize) -> bool,
    (into, does, args): (Option<Slot>, &Does, &[Slot]),
) -> bool {
    let does = does.itself();
    // A function of the program that may keep it needs a pointer.
    let calls = matches!(
        does,
        Does::Function { .. } | Does::Method { .. } | Does::Static { .. } | Does::Value(_)
    );

    let is_place = |slot: &Slot| {
        let kept = &body.slots[*slot];
        kept.is_part || guests[*slot] && matches!(kept.ty, Type::Class(..))
    };
    let name = does.name();
    let is_kept = |(at, slot): (usize, &Slot)| {
        let is_taken = name.as_ref().is_some_and(|name| takes(name, at));
        is_place(slot) && !does.views().contains(&at) && !is_taken
    };
    if calls && args.iter().enumerate().any(is_kept) {
        return true;
    }

    doubled(body, into, does, args).is_some()
}

/// The list or the dict whose `own` things a builtin operation would have somewhere else, too.
pub fn doubled(body: &Body, into: Option<Slot>, does: &Does, args: &[Slot]) -> Option<Slot> {
    let of = args.iter().find(|arg| body.slots[**arg].ty.has_own_parts())?;
    copied(body, into, does, args, *of).then_some(*of)
}

/// Whether the operation gives a second home to an element of this collection.
pub(super) fn copied(
    body: &Body,
    into: Option<Slot>,
    does: &Does,
    args: &[Slot],
    of: Slot,
) -> bool {
    let does = does.itself();
    let is_of_keys =
        matches!(does, Does::Entry(Seen::Keys) | Does::Part(Method::Keys) | Does::Items);
    if is_of_keys && matches!(body.slots[of].ty.bare(), Type::Dict(..)) {
        return false;
    }

    operation(body, does, args, into).is_some_and(|row| row.shares || row.leaves_it())
}
