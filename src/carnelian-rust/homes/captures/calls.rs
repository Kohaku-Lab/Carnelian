//! Transfers of function values at calls, including calls in other closures.

use std::collections::BTreeSet;

use crate::contracts::Use;
use crate::homes::{operation, Reach, Summaries};
use crate::program::Mode;
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};
use crate::types::Type;

use super::Binding;

impl Reach {
    /// Whether a result or writable argument could carry a function value beyond a call.
    fn can_keep_callback(&self, ty: &Type) -> bool {
        self.within(ty).iter().any(|one| {
            matches!(
                one,
                Type::Function(_)
                    | Type::Iterator(_)
                    | Type::Any(..)
                    | Type::Param(_)
                    | Type::Broken
            ) || self.hides(one)
        })
    }
}

/// Parameters that can stand for a function on their own, including generic arguments.
fn callback(ty: &Type) -> bool {
    matches!(ty.bare(), Type::Function(_) | Type::Param(_) | Type::Any(..))
}

/// A parameter can escape via a result, a writable input or a recipient outside the function.
/// Where such a destination exists, only proven synchronous uses are safe.
pub(in crate::homes) fn retained(
    body: &Body,
    reach: &Reach,
    summaries: &Summaries,
) -> BTreeSet<Slot> {
    let params = body.slots.iter().take_while(|one| one.given.is_some());
    let callbacks = params.clone().enumerate().filter_map(|(i, p)| callback(&p.ty).then_some(i));
    let mut callbacks: BTreeSet<_> = callbacks.collect();
    if callbacks.is_empty() {
        return callbacks;
    }

    let mut writable = params.filter(|p| p.given == Some(Mode::Mutable));
    let outside = writable.any(|p| reach.can_keep_callback(&p.ty));
    let mut places = Places { outside, ..Places::default() };
    places.inspect(&Calls { body, reach, summaries }, &body.lines);
    if !places.delayed {
        callbacks.retain(|at| places.outside && places.passed.contains(at));
    }
    callbacks
}

/// Potential destinations and every use that is not known to end here.
#[derive(Default)]
struct Places {
    delayed: bool,
    outside: bool,
    passed: BTreeSet<Slot>,
}

impl Places {
    /// A call can keep an argument independently of the enclosing function's own result or inputs.
    fn call(&mut self, calls: &Calls, does: &Does, args: &[Slot], into: Option<Slot>) {
        for (at, &slot) in args.iter().enumerate() {
            if !calls.reach.can_keep_callback(&calls.body.slots[slot].ty) {
                continue;
            }
            if calls.keeps(does, args, into, at) {
                self.outside = true;
                self.passed.insert(slot);
            }
        }
    }

    /// A nested call can hand a capture to the outside even if it gives back nothing.
    fn inspect(&mut self, calls: &Calls, lines: &[Line]) {
        for line in lines {
            match &line.step {
                Step::Suspend(_) | Step::Rust(_) => self.delayed = true,
                Step::Call { does, args, into } | Step::Try { does, args, into, .. } => {
                    self.call(calls, does, args, *into);
                }
                Step::Leave { to, with } => {
                    if let (Way::Caller, Some(slot)) = (to, with) {
                        self.outside |= calls.reach.can_keep_callback(&calls.body.slots[*slot].ty);
                    }
                    self.passed.extend(with);
                }

                Step::Make { into, what } => self.made(calls, *into, what),
                Step::Name { place, .. } => {
                    self.passed.insert(place.root);
                }
                Step::Put { from, .. } => {
                    self.passed.insert(*from);
                }

                Step::Open { on, .. } => {
                    self.passed.insert(*on);
                }
                Step::Batch { input, .. } => {
                    self.passed.insert(*input);
                }

                // These only direct control flow. Their blocks are visited below.
                Step::Choose { .. }
                | Step::Begin
                | Step::Together(_)
                | Step::Scope { .. }
                | Step::Loop { .. }
                | Step::Catch { .. } => {}
            }

            for block in line.step.below() {
                self.inspect(calls, block);
            }
        }
    }

    /// A composite or closure may be another way to reach any of its components.
    fn made(&mut self, calls: &Calls, into: Slot, what: &Make) {
        match what {
            Make::Const { .. } => {
                self.outside |= calls.reach.can_keep_callback(&calls.body.slots[into].ty);
            }

            Make::Some(_)
            | Make::Tuple(_)
            | Make::List(_)
            | Make::Fixed(_)
            | Make::Set(_)
            | Make::Dict(_)
            | Make::Object { .. }
            | Make::Variant { .. }
            | Make::Closure { .. } => {
                self.passed.extend(what.parts());
            }

            Make::Failed
            | Make::Exception
            | Make::Int(_)
            | Make::Limit(_)
            | Make::BigInt(..)
            | Make::Float(_)
            | Make::Bool(_)
            | Make::Text(_)
            | Make::Written(_)
            | Make::Bytes(_)
            | Make::Nothing => {}
        }
    }
}

/// The same recipients are used to summarize a function and to check its callers.
struct Calls<'a> {
    body: &'a Body,
    reach: &'a Reach,
    summaries: &'a Summaries,
}

impl Calls<'_> {
    /// Only an explicit loan, direct invocation or a callee summary can rule out retention.
    fn keeps(&self, does: &Does, args: &[Slot], into: Option<Slot>, at: usize) -> bool {
        let contract = || {
            operation(self.body, does, args, into)
                .is_none_or(|row| !matches!(row.use_of(at), Use::Look | Use::Change | Use::Reuse))
        };

        match does {
            Does::Function { .. } | Does::Method { .. } | Does::Static { .. } => {
                let summary = does.name().and_then(|key| self.summaries.get(&key));
                !callback(&self.body.slots[args[at]].ty)
                    || summary.is_none_or(|one| one.retained.contains(&at))
            }
            Does::Await(inner) => self.keeps(inner, args, into, at),
            Does::Crate(call) => call.keeps_callback(at),
            Does::Value(_) => at != 0 && self.can_keep(args[0]),

            Does::Deferred(..) | Does::New { .. } => true,

            Does::OfClass { .. } | Does::Builtin(_) | Does::Part(_) => contract(),
            Does::SharedOwner | Does::AnotherReader | Does::ReadShared => contract(),
            Does::AfterReaders | Does::HashOwn | Does::Looks(_) => contract(),
            Does::HandsOver | Does::Holds | Does::LetGo => contract(),
            Does::Compute(_) | Does::Negate | Does::Compare(_) => contract(),
            Does::Not | Does::Truth | Does::As | Does::IsNone { .. } => contract(),
            Does::IsVariant(_) | Does::IsInstance(_) | Does::Contains => contract(),
            Does::Join | Does::Repeat | Does::Slice { .. } => contract(),
            Does::AddFloat | Does::TotalFloat | Does::Options(_) => contract(),

            Does::Format(_) | Does::FormatSize { .. } | Does::Says | Does::Because => contract(),
            Does::Delete | Does::Swap | Does::DeleteSlice { .. } | Does::PutSlice { .. } => {
                contract()
            }
            Does::Order { .. } | Does::Best { .. } | Does::Consider { .. } => contract(),
            Does::Winner | Does::MovesAll | Does::Items => contract(),
            Does::Count | Does::HasCount(_) | Does::Range { .. } => contract(),
            Does::Iterate(_) | Does::Next { .. } => contract(),
            Does::Walk | Does::WalkBack | Does::Entry(_) => contract(),
        }
    }

    /// A function value has only its signature to rule out possible destinations.
    fn can_keep(&self, callee: Slot) -> bool {
        let Type::Function(sig) = &self.body.slots[callee].ty else { return true };
        self.reach.can_keep_callback(&sig.gives)
            || sig.takes.iter().any(|one| one.mutable && self.reach.can_keep_callback(&one.ty))
    }
}

impl Binding<'_> {
    /// A callback can occur more than once, at positions with different lifetimes.
    pub(super) fn kept(&self, does: &Does, args: &[Slot], into: Option<Slot>, slot: Slot) -> bool {
        let calls = Calls { body: self.body, reach: self.reach, summaries: self.summaries };
        args.iter().enumerate().any(|(at, one)| *one == slot && calls.keeps(does, args, into, at))
    }
}
