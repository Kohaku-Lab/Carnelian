//! What stands right in an enum, which never changes. What it has a pointer to may.

use std::collections::BTreeMap;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::parts::{changes, each, follows};
use crate::homes::lent::saying::said;
use crate::program::{Param, Program, Variant};
use crate::source::Span;
use crate::steps::{Body, Shape, Slot, Step};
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

/// Adds what a step takes out of an enum, or out of something that is there.
fn finds(program: &Program, body: &Body, step: &Step, fixed: &mut Fixed) {
    let Step::Open { shape: Shape::Variant { of, name }, parts, .. } = step else {
        return follows(body, step, fixed);
    };

    for (at, slot) in parts.iter().enumerate() {
        let Some(slot) = slot.filter(|slot| body.slots[*slot].is_part) else { continue };
        let mut variants = program.variants(of).iter();
        let with_pointer = variants.find(|one| one.name == *name).map(|one| written(one, at));
        fixed.insert(slot, (short(of).to_owned(), with_pointer.unwrap_or_default()));
    }
}

/// How a variant is written once its part at `at` is a pointer.
fn written(one: &Variant, at: usize) -> String {
    let part = |(place, part): (usize, &Param)| match &part.ty {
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
