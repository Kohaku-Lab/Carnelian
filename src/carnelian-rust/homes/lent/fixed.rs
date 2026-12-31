//! What stands right in an enum, which never changes.
//!
//! Such a value is copied wherever that costs less, with all that stands in it. Nobody can tell as long as nothing
//! there changes. What it has a pointer to is shared, and may.

use std::collections::BTreeMap;

use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::Uses;
use crate::homes::lent::saying::said;
use crate::program::{Program, Variant};
use crate::source::Span;
use crate::steps::{Body, Kind as Holds, Line, Shape, Slot, Step};
use crate::types::{short, Type};

/// For each slot that stands right in an enum: that enum, and its variant with a pointer in place of the thing.
pub type Fixed = BTreeMap<Slot, (String, String)>;

/// The slots of a function for what stands right in an enum, under every name.
pub fn fixed(program: &Program, body: &Body) -> Fixed {
    let mut fixed = Fixed::new();
    loop {
        let before = fixed.len();
        each(&body.lines, &mut |line| finds(program, body, &line.step, &mut fixed));
        if fixed.len() == before {
            return fixed;
        }
    }
}

/// Everything that would change there.
pub fn changed(body: &Body, fixed: &Fixed) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if !fixed.is_empty() {
        each(&body.lines, &mut |line| {
            let slot = changes(body, &line.step).into_iter().find(|slot| fixed.contains_key(slot));
            found.extend(slot.map(|slot| refused(body, slot, &fixed[&slot], line.span)));
        });
    }
    found
}

/// Does something for each of these lines and all below them.
fn each<'a>(lines: &'a [Line], does: &mut impl FnMut(&'a Line)) {
    for line in lines {
        does(line);
        line.step.below().into_iter().for_each(|below| each(below, does));
    }
}

/// Adds what a step takes out of an enum, or out of something that is there.
fn finds(program: &Program, body: &Body, step: &Step, fixed: &mut Fixed) {
    let (into, from) = match step {
        Step::Open { shape: Shape::Variant { of, name }, parts, .. } => {
            for (at, slot) in parts.iter().enumerate() {
                let Some(slot) = slot.filter(|slot| body.slots[*slot].is_part) else { continue };
                let with_pointer = variant(program, of, name).map(|one| written(one, at));
                fixed.insert(slot, (short(of).to_owned(), with_pointer.unwrap_or_default()));
            }
            return;
        }

        // What was known not to be `None` is still the same thing.
        Step::Open { on, parts, .. } => {
            let Some(from) = fixed.get(on).cloned() else { return };
            parts.iter().flatten().for_each(|slot| drop(fixed.insert(*slot, from.clone())));
            return;
        }
        Step::Name { into, place } => (*into, vec![place.root]),
        Step::Put { place, from } if place.path.is_empty() => (place.root, vec![*from]),
        Step::Call { into: Some(into), args, .. } => (*into, args.clone()),
        Step::Try { into: Some(into), args, .. } => (*into, args.clone()),
        _ => return,
    };

    // Another name for all of it is there as well, also one that had something of its own before.
    let is_same = match step {
        Step::Name { place, .. } | Step::Put { place, .. } => place.path.is_empty(),
        _ => false,
    };
    let kept = &body.slots[into];
    let is_there = is_same || kept.is_part || kept.kind == Holds::Walk;
    if let Some(from) = from.iter().find_map(|slot| fixed.get(slot)).filter(|_| is_there) {
        fixed.insert(into, from.clone());
    }
}

/// The slots whose things a step changes, where they are.
fn changes(body: &Body, step: &Step) -> Vec<Slot> {
    let by_call = match step {
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => {
            does.changes().iter().map(|at| args[*at]).collect()
        }
        Step::Put { place, .. } if !place.path.is_empty() => vec![place.root],
        _ => Vec::new(),
    };
    let wants = Uses::of(body, step).wants.into_iter();
    let changed = wants.filter(|(_, want)| matches!(want, crate::homes::Want::Use(Use::Change)));
    let all = by_call.into_iter().chain(changed.map(|(slot, _)| slot));
    // To go on to the next item changes only the walk.
    all.filter(|slot| body.slots[*slot].kind != Holds::Walk).collect()
}

/// The variant of an enum with this name.
fn variant<'a>(program: &'a Program, of: &str, name: &str) -> Option<&'a Variant> {
    let mut all = program.enums.iter().chain(&program.other_enums);
    all.find(|one| one.name == of)?.variants.iter().find(|one| one.name == name)
}

/// How a variant is written once its part at `at` is a pointer.
fn written(one: &Variant, at: usize) -> String {
    let part = |(place, part): (usize, &crate::program::Param)| match &part.ty {
        Type::Own(inner) if place == at => format!("{}: {}", part.name, pointers(inner)),
        ty => format!("{}: {ty}", part.name),
    };
    let parts: Vec<String> = one.parts.iter().enumerate().map(part).collect();
    format!("{}({})", one.name, parts.join(", "))
}

/// The same type without a thing that stands right in another one.
fn pointers(ty: &Type) -> Type {
    ty.mapped(&mut |one| match one {
        Type::Own(inner) => *inner,
        one => one,
    })
}

/// Says that an enum never changes.
fn refused(body: &Body, slot: Slot, (of, variant): &(String, String), span: Span) -> Diagnostic {
    let name = said(body, slot).map(|(name, _)| name).filter(|name| !name.contains("..."));
    let what = name.as_ref().map_or_else(|| "this".to_owned(), |name| format!("`{name}`"));
    let message = format!("{what} stands right in a `{of}`, and what an enum holds never changes");
    let copied = name.unwrap_or_else(|| "...".to_owned());

    Diagnostic::new(Kind::Type, span, message)
        .or("let the enum have a pointer", variant.clone())
        .or("change one of your own", format!("own = clone({copied})"))
}
