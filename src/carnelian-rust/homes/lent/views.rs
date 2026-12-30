//! What a function only borrows stays with whoever lent it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::holding::held;
use crate::source::Span;
use crate::steps::{Body, Line, Slot, Step};

/// Everything that keeps a `view` for longer than the function runs, or lends it twice at once, and what
/// would let something that stands in a list be somewhere else, too.
pub fn kept(body: &Body) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    if body.slots.iter().any(|slot| slot.is_view || slot.is_part) {
        lines(body, &body.lines, &mut found);
    }
    found
}

/// Goes through these lines and the blocks below them.
fn lines(body: &Body, all: &[Line], found: &mut Vec<Diagnostic>) {
    for line in all {
        let all = held(body, &line.step, &|does, at| does.views().contains(&at));
        let views = all.into_iter().filter(|slot| {
            let one = &body.slots[*slot];
            one.is_view
                && (one.given.is_some() || !matches!(line.step, crate::steps::Step::Name { .. }))
        });
        found.extend(views.map(|slot| refused(body, slot, line.span)));

        let parts = moved(body, &line.step);
        found.extend(parts.into_iter().map(|slot| taken(body, slot, line)));
        line.step.below().into_iter().for_each(|below| lines(body, below, found));
    }
}

/// The names of what stands in a list that a step would give another place. Another name for it is none.
fn moved(body: &Body, step: &Step) -> Vec<Slot> {
    let is_part = |slot: &Slot| body.slots[*slot].is_part;
    match step {
        Step::Name { .. } => Vec::new(),
        Step::Put { place, .. } if place.path.is_empty() => Vec::new(),
        step => held(body, step, &|_, _| true).into_iter().filter(is_part).collect(),
    }
}

/// Says that something stands in a list, and nowhere else.
fn taken(body: &Body, slot: Slot, line: &Line) -> Diagnostic {
    let name = body.slots[slot].name.clone().unwrap_or_else(|| "this".to_owned());
    let shown = if body.slots[slot].name.is_some() { format!("`{name}`") } else { name.clone() };
    let message = format!("{shown} stands right in a list or a dict, and cannot be elsewhere, too");
    let wrong = Diagnostic::new(Kind::Type, line.span, message);

    // Whoever gets a copy would change that, and not what stands in the list.
    match line.step {
        Step::Leave { .. } => wrong.or("give its number", "-> int".to_owned()),
        _ => wrong.or("put a copy there", format!("clone({name})")),
    }
    .or("let the list have pointers", format!("list[{}]", body.slots[slot].ty))
}

/// Says that a parameter is only lent.
fn refused(body: &Body, slot: Slot, span: Span) -> Diagnostic {
    let name = body.slots[slot].name.as_deref().unwrap_or_default();
    let message = format!("`{name}` is a `view`, which is only lent here, and this would keep it");
    Diagnostic::new(Kind::Type, span, message)
        .or("keep one of your own", format!("own = clone({name})"))
        .or("take the object itself", format!("{name}: {}", body.slots[slot].ty))
}
