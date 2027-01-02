//! What a line may do to objects that somebody borrows meanwhile.

use std::collections::BTreeMap;

use crate::contracts::{Effects, Runs, Use};
use crate::homes::choosing::uses::{Uses, Want};
use crate::homes::reach::Reach;
use crate::steps::{Body, Does, Make, Slot, Step};
use crate::types::Type;

/// What the functions of the program may do, by their names.
pub type AllEffects = BTreeMap<String, Effects>;

/// What runs because of a line, besides what it does with its own slots.
pub fn touches(body: &Body, step: &Step, uses: &Uses, all: &AllEffects, reach: &Reach) -> Effects {
    let (mut effects, calls) = runs(body, step, uses, reach);
    if let Some(name) = calls {
        match all.get(&name) {
            Some(known) => {
                effects.joins(known);
            }
            None => effects.unseen = true,
        }
    }
    effects
}

/// What a line does itself, and the function of the program that it calls.
pub fn itself(body: &Body, step: &Step, uses: &Uses, reach: &Reach) -> (Effects, Option<String>) {
    let (mut effects, calls) = runs(body, step, uses, reach);
    effects.joins(&with_slots(body, uses, |_| true));
    (effects, calls)
}

/// What a line does with those of its slots that `is_it` says yes to.
pub fn with_slots(body: &Body, uses: &Uses, is_it: impl Fn(Slot) -> bool) -> Effects {
    let mut effects = Effects::default();
    for (slot, want) in uses.wants.iter().filter(|(slot, _)| is_it(*slot)) {
        let known = match want {
            Want::Use(Use::Change) => &mut effects.changes,
            _ => &mut effects.looks,
        };
        known.push(body.slots[*slot].ty.bare().clone());
    }
    effects
}

/// What runs because of a line, and the function of the program that it calls.
fn runs(body: &Body, step: &Step, uses: &Uses, reach: &Reach) -> (Effects, Option<String>) {
    let mut effects = Effects::default();
    let mut calls = None;
    let ty = |slot: Slot| body.slots[slot].ty.bare().clone();

    // The methods of a class run where its objects are compared, shown or looked for.
    let has_methods = |slot: &Slot| reach.has_methods(&ty(*slot));
    let runs_methods = uses.runs.iter().any(|one| *one != Runs::Calls)
        && uses.wants.iter().any(|(slot, _)| has_methods(slot));
    effects.unseen |= runs_methods || uses.runs.contains(&Runs::Calls);

    match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
            // Which method runs is only known by the object that comes.
            let is_open = |slot: &Slot| reach.is_open(&ty(*slot));
            let is_method = matches!(does.itself(), Does::Method { .. });
            effects.unseen |= is_method && args.first().is_some_and(is_open);
            // Fields that are left out get what their class says, which may be the value of any call.
            effects.unseen |= matches!(does, Does::New { left_out, .. } if !left_out.is_empty());
            effects.unseen |= matches!(does, Does::Await(_));
            calls = name(does).filter(|function| !Effects::arguments_only(function));
        }

        // It is worked out where it is read first, by lines that stand somewhere else.
        Step::Suspend(_)
        | Step::Make { what: Make::Const { lazy: true, .. }, .. }
        | Step::Rust(_) => {
            effects.unseen = true;
        }
        _ => {}
    }
    (effects, calls)
}

/// The function of the program that runs here. One that makes an object is `__init__`.
fn name(does: &Does) -> Option<String> {
    let name = does.name()?;
    Some(match name.strip_suffix("::new") {
        Some(class) => format!("{class}.__init__"),
        None => name,
    })
}

/// Whether such effects reach something of one of these types, which is borrowed. `alone` says that nobody
/// else may even look at it.
pub fn reaches(effects: &Effects, borrowed: &[Type], alone: bool, reach: &Reach) -> bool {
    let meets = |all: &[Type]| {
        all.iter().any(|ty| {
            let parts = reach.directly(ty);
            borrowed.iter().any(|one| {
                // It may stand right in an object, in a field that nobody sees here.
                let is_hidden = [one, ty].into_iter().any(|of| reach.hides(of.bare().held()));
                is_hidden && one.can_change() && ty.can_change()
                    || parts.iter().any(|part| reach.may_be(one, part))
                    || reach.directly(one).iter().any(|part| reach.may_be(part, ty))
            })
        })
    };

    effects.unseen || meets(&effects.changes) || alone && meets(&effects.looks)
}
