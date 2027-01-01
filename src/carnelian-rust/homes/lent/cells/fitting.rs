//! What a function cannot do where its caller says how the items of a list or a dict are had.
//!
//! Such items are plain borrows in Rust, and nothing is known there of how two of them compare or are copied.

use crate::contracts::Use;
use crate::homes::{too_long, Reach, Uses, Want};
use crate::program::{CellView, Comparison};
use crate::source::SourceFile;
use crate::steps::{Body, Does, Line, Slot, Step};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// It asks how items compare, print or are copied.
const WHOLE: &str = "looks at all of its items at once";
/// The part would need a name that its item knows of.
const PART: &str = "changes a part of an item under a name";
/// Rust lets nobody change a list while one of its items is borrowed.
const NAME: &str = "has a name for an item while others change";

/// Notes the first line of a function that is right for one kind of items only, and why.
pub fn unfit(body: &Body, lines: &[&Line], view: &mut CellView, reach: &Reach, file: &SourceFile) {
    let is_whole = |line: &&&Line| is_whole(body, &line.step, view);
    let is_part = |line: &&&Line| is_part(body, lines, &line.step, view);

    let identity = lines.iter().find_map(|line| {
        let Step::Call { does: Does::Compare(Comparison::Is | Comparison::IsNot), args, .. } =
            &line.step
        else {
            return None;
        };
        let asks = args.iter().any(|slot| view.items.contains(slot));
        asks.then_some((line.span, "needs an item's shared identity"))
    });
    let whole = lines.iter().find(is_whole).map(|line| (line.span, WHOLE));
    let part = || lines.iter().find(is_part).map(|line| (line.span, PART));
    let name = || too_long(body, reach, view).map(|span| (span, NAME));

    let found = identity.or(whole).or_else(part).or_else(name);
    view.unfit = found.map(|(at, why)| (view.id.1.clone(), file.place(at.start).line, why));
}

/// Whether a step needs to know what the items are, because it does something with all of them.
fn is_whole(body: &Body, step: &Step, view: &CellView) -> bool {
    let (Step::Call { does, args, .. } | Step::Try { does, args, .. }) = step else { return false };
    if !args.iter().any(|slot| view.collections.contains(slot)) {
        return false;
    }

    match does.itself() {
        Does::Part(method) => {
            matches!(method, Method::Index | Method::Count | Method::Remove | Method::Copy)
        }
        Does::Builtin(function) => !matches!(function, Function::Len | Function::Bool),
        Does::Contains => !matches!(body.slots[args[0]].ty.bare(), Type::Dict(..)),
        Does::Order { by_keys, .. } => !by_keys,
        Does::Compare(_) | Does::Format(_) => true,
        _ => false,
    }
}

/// Whether a step gives a part that stands right in an item a name through which it changes.
fn is_part(body: &Body, lines: &[&Line], step: &Step, view: &CellView) -> bool {
    let Step::Name { into, place } = step else { return false };
    let is_there = view.items.contains(&place.root) && !place.path.is_empty();
    is_there
        && body.slots[*into].is_part
        && lines.iter().any(|line| changes(body, &line.step, *into))
}

/// Whether a step may change what a slot has, or gives it another name that may do so.
fn changes(body: &Body, step: &Step, slot: Slot) -> bool {
    let by_call = match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
            does.changes().iter().any(|at| args[*at] == slot)
        }
        _ => false,
    };
    let mut wants = Uses::of(body, step).wants.into_iter();
    let is_it = |want| matches!(want, Want::Use(Use::Change) | Want::Name(_));
    by_call || wants.any(|(one, want)| one == slot && is_it(want))
}
