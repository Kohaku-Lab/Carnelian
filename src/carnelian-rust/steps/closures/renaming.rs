//! Lets lines use another slot in place of one.

use crate::steps::{Line, Link, Make, Place, Slot, Step};

/// Puts `to` wherever these lines, and those below them, name the slot `from`.
pub fn rename(lines: &mut [Line], from: Slot, to: Slot) {
    for line in lines {
        let slots = named(&mut line.step).into_iter().filter(|slot| **slot == from);
        slots.for_each(|slot| *slot = to);
        line.step.below_mut().into_iter().for_each(|below| rename(below, from, to));
    }
}

/// Each slot that a step itself names, to change it.
fn named(step: &mut Step) -> Vec<&mut Slot> {
    match step {
        Step::Make { into, what } => std::iter::once(into).chain(parts(what)).collect(),
        Step::Name { into: one, place } | Step::Put { place, from: one } => {
            std::iter::once(one).chain(around(place)).collect()
        }
        Step::Call { into, args, .. } => args.iter_mut().chain(into).collect(),
        Step::Try { into, args, error, .. } => args.iter_mut().chain(into).chain([error]).collect(),

        Step::Begin => Vec::new(),
        Step::Choose { on, .. } | Step::Suspend(on) => vec![on],
        Step::Open { on, parts, .. } => parts.iter_mut().flatten().chain([on]).collect(),
        Step::Catch { handlers, .. } => handlers.iter_mut().map(|one| &mut one.into).collect(),
        Step::Leave { with, .. } => with.iter_mut().collect(),
        Step::Batch { input, params, into, .. } => {
            [input, into].into_iter().chain(params).collect()
        }
        Step::Together(_) | Step::Loop { .. } | Step::Scope { .. } | Step::Rust(_) => Vec::new(),
    }
}

/// The slots in a place.
fn around(place: &mut Place) -> Vec<&mut Slot> {
    let on_the_way = place.path.iter_mut().filter_map(|link| match link {
        Link::Item(at) | Link::Key(at) => Some(at),
        _ => None,
    });
    std::iter::once(&mut place.root).chain(on_the_way).collect()
}

/// The slots that something new is made of, and the parameters of a function.
fn parts(what: &mut Make) -> Vec<&mut Slot> {
    match what {
        Make::Some(one) => vec![one],
        Make::Tuple(all) | Make::List(all) | Make::Fixed(all) | Make::Set(all) => {
            all.iter_mut().collect()
        }
        Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => {
            all.iter_mut().collect()
        }

        Make::Dict(entries) => entries.iter_mut().flat_map(|(key, one)| [key, one]).collect(),
        Make::Closure { params, captures, .. } => params.iter_mut().chain(captures).collect(),
        _ => Vec::new(),
    }
}
