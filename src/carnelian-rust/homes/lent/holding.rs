//! Which objects somebody has after a step, as objects of their own.

use crate::steps::{Does, Link, Slot, Step, Way};
use crate::types::builtins::{Function, Method};

/// The slots whose objects somebody has after this step. `stays` says which arguments of a function of the
/// program are only lent to it.
pub fn held(step: &Step, stays: &dyn Fn(&Does, usize) -> bool) -> Vec<Slot> {
    match step {
        Step::Name { place, .. } if place.path.is_empty() => vec![place.root],
        Step::Put { place, from } => {
            let key = place.path.last().and_then(|link| match link {
                Link::Key(key) => Some(*key),
                _ => None,
            });
            std::iter::once(*from).chain(key).collect()
        }

        Step::Leave { to: Way::Caller, with } => with.iter().copied().collect(),
        Step::Make { what, .. } => what.parts(),
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
            let is_held = |at: &usize| holds(does.itself(), *at, args.len(), stays);
            (0..args.len()).filter(is_held).map(|at| args[at]).collect()
        }
        _ => Vec::new(),
    }
}

/// Whether somebody has the argument at a place after the call, or the call gives that very object.
fn holds(does: &Does, at: usize, count: usize, stays: &dyn Fn(&Does, usize) -> bool) -> bool {
    match does {
        Does::Function { .. } | Does::Method { .. } | Does::Static { .. } => !stays(does, at),
        Does::New { .. } | Does::Value | Does::HandsOver | Does::Holds => true,
        Does::As | Does::Because | Does::Options(_) => true,

        // The least of several is one of them.
        Does::Builtin(Function::Min | Function::Max) => count > 1,
        Does::Part(Method::Append | Method::Insert | Method::Add | Method::SetDefault) => at > 0,
        Does::Part(Method::Get | Method::Pop) => at > 1,

        // These only look at what they get, or change it where it is.
        Does::Builtin(_) | Does::Part(_) | Does::Crate(_) | Does::Await(_) => false,
        Does::HashOwn | Does::Compute(_) | Does::Negate | Does::Compare(_) | Does::Not => false,
        Does::Truth | Does::IsNone { .. } | Does::IsVariant(_) | Does::IsInstance(_) => false,
        Does::Join | Does::Repeat | Does::Contains | Does::Slice { .. } | Does::Format(_) => false,
        Does::Delete | Does::DeleteSlice { .. } | Does::PutSlice { .. } | Does::Says => false,
        Does::Order { .. } | Does::Items | Does::Count | Does::HasCount(_) => false,
        Does::Range { .. } | Does::Next { .. } | Does::Walk | Does::Entry(_) | Does::Looks(_) => {
            false
        }
        Does::LetGo | Does::Swap | Does::HoldsLent | Does::MovesAll => false,
    }
}
