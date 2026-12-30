//! What a function only borrows stays with whoever lent it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::source::Span;
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};
use crate::types::builtins::Method;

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
        let views = held(&line.step).into_iter().filter(|slot| body.slots[*slot].is_view);
        found.extend(views.map(|slot| refused(body, slot, line.span)));
        line.step.below().into_iter().for_each(|below| lines(body, below, found));
    }
}

/// The slots whose objects somebody has afterwards, as objects of their own.
fn held(step: &Step) -> Vec<Slot> {
    match step {
        Step::Name { place, .. } if place.path.is_empty() => vec![place.root],
        Step::Put { from, .. } => vec![*from],
        Step::Leave { to: Way::Caller, with } => with.iter().copied().collect(),
        Step::Make { what, .. } => parts(what),
        Step::Call { does, args, .. } | Step::Try { does, args, .. } => given(does.itself(), args),
        _ => Vec::new(),
    }
}

/// The slots that something new is made of.
pub(super) fn parts(what: &Make) -> Vec<Slot> {
    match what {
        Make::Some(one) => vec![*one],
        Make::Tuple(all) | Make::List(all) | Make::Set(all) => all.clone(),
        Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => all.clone(),
        Make::Dict(entries) => entries.iter().flat_map(|(key, value)| [*key, *value]).collect(),
        Make::Closure { captures, .. } => captures.clone(),
        _ => Vec::new(),
    }
}

/// The arguments that a call gets as objects.
fn given(does: &Does, args: &[Slot]) -> Vec<Slot> {
    let but = |views: &[usize]| {
        let others = args.iter().enumerate().filter(|(at, _)| !views.contains(at));
        others.map(|(_, arg)| *arg).collect()
    };

    match does {
        Does::Function { views, .. } | Does::Method { views, .. } | Does::Static { views, .. } => {
            but(views)
        }
        Does::New { .. } | Does::Value => args.to_vec(),
        Does::Part(Method::Append | Method::Insert | Method::Add | Method::SetDefault) => but(&[0]),
        _ => Vec::new(),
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
