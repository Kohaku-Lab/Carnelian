//! What a function only borrows stays with whoever lent it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::holding::held;
use crate::source::Span;
use crate::steps::{Body, Line, Slot};

/// Everything that keeps a `view` for longer than the function runs, or lends it twice at once.
pub fn kept(body: &Body) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if body.slots.iter().any(|slot| slot.is_view) {
        lines(body, &body.lines, &mut found);
    }
    found
}

/// Goes through these lines and the blocks below them.
fn lines(body: &Body, all: &[Line], found: &mut Vec<Diagnostic>) {
    for line in all {
        let all = held(&line.step, &|does, at| does.views().contains(&at));
        let views = all.into_iter().filter(|slot| body.slots[*slot].is_view);
        found.extend(views.map(|slot| refused(body, slot, line.span)));
        line.step.below().into_iter().for_each(|below| lines(body, below, found));
    }
}

/// Says that a parameter is only lent.
fn refused(body: &Body, slot: Slot, span: Span) -> Diagnostic {
    let name = body.slots[slot].name.as_deref().unwrap_or_default();
    let message = format!("`{name}` is a `view`, which is only lent here, and this would keep it");
    Diagnostic::new(Kind::Type, span, message)
        .or("keep one of your own", format!("own = clone({name})"))
        .or("take the object itself", format!("{name}: {}", body.slots[slot].ty))
}
