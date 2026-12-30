//! What a function only borrows stays with whoever lent it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::holding::{doubled, held};
use crate::homes::lent::saying::said;
use crate::homes::lent::Lends;
use crate::source::Span;
use crate::steps::{Body, Does, Kept, Line, Slot, Step};
use crate::types::Type;

/// Everything that keeps a `view` for longer than the function runs, or lends it twice at once, and what
/// would let something that stands in a list be somewhere else, too.
pub fn kept(body: &Body, lends: &Lends) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let matters = |slot: &Kept| slot.is_view || slot.is_part || slot.ty.has_own_parts();
    if body.slots.iter().any(matters) {
        lines(body, &body.lines, lends, &mut found);
    }
    found
}

/// Goes through these lines and the blocks below them.
fn lines(body: &Body, all: &[Line], lends: &Lends, found: &mut Vec<Diagnostic>) {
    for line in all {
        // A function that only uses a thing while it runs may have it from anywhere.
        let stays = |does: &Does, at: usize| {
            let known = does.name().and_then(|name| lends.get(&name));
            does.views().contains(&at) || known.is_some_and(|all| all.contains(&at))
        };

        let all = held(body, &line.step, &|does, at| {
            let ty = line.step.arg(at).map(|slot| &body.slots[slot].ty);
            does.views().contains(&at) || matches!(ty, Some(Type::Class(..))) && stays(does, at)
        });
        let views = all.into_iter().filter(|slot| {
            let one = &body.slots[*slot];
            one.is_view
                && (one.given.is_some() || !matches!(line.step, crate::steps::Step::Name { .. }))
        });
        found.extend(views.map(|slot| refused(body, slot, line.span)));

        if let Step::Call { into, does, args } = &line.step {
            found.extend(doubled(body, *into, does, args).map(|slot| twice(body, slot, line)));
        }

        found.extend(both(body, line));
        let parts = moved(body, &line.step, &stays);
        found.extend(parts.into_iter().map(|slot| taken(body, slot, line)));
        line.step.below().into_iter().for_each(|below| lines(body, below, lends, found));
    }
}

/// The names of what stands in a list that a step would give another place. Another name for it is none.
fn moved(body: &Body, step: &Step, stays: &dyn Fn(&Does, usize) -> bool) -> Vec<Slot> {
    let is_part = |slot: &Slot| body.slots[*slot].is_part;
    match step {
        Step::Name { .. } => Vec::new(),
        Step::Put { place, .. } if place.path.is_empty() => Vec::new(),
        step => held(body, step, stays).into_iter().filter(is_part).collect(),
    }
}

/// Says that something stands in a list, and nowhere else.
fn taken(body: &Body, slot: Slot, line: &Line) -> Diagnostic {
    let (name, span) = said(body, slot).unwrap_or_else(|| ("...".to_owned(), None));
    let what = if name == "..." { "this".to_owned() } else { format!("`{name}`") };
    let who = match &line.step {
        Step::Call { does, .. } | Step::Try { does, .. } => does.name(),
        _ => None,
    };

    let message = match who.as_deref().and_then(|who| who.rsplit(['.', ':']).next()) {
        Some(who) => {
            format!(
                "{what} stands right in a list or a dict, and `{who}` would keep it elsewhere, too"
            )
        }
        None => format!("{what} stands right in a list or a dict, and cannot be elsewhere, too"),
    };
    let wrong = Diagnostic::new(Kind::Type, span.unwrap_or(line.span), message);

    // Whoever gets a copy would change that, and not what stands in the list.
    match line.step {
        Step::Leave { .. } => wrong.or("give its number", "-> int".to_owned()),
        _ => wrong.or("put a copy there", format!("clone({name})")),
    }
    .or("let the list have pointers", format!("list[{}]", body.slots[slot].ty))
}

/// Says that a name for something that stands in a list would be one for something else, too.
fn both(body: &Body, line: &Line) -> Option<Diagnostic> {
    let (into, from) = match &line.step {
        Step::Name { into, place } if place.path.is_empty() => (*into, place.root),
        Step::Put { place, from } if place.path.is_empty() => (place.root, *from),
        _ => return None,
    };

    let is_part = |slot: Slot| body.slots[slot].is_part;
    if !is_part(into) || is_part(from) {
        return None;
    }

    let ty = &body.slots[into].ty;
    let place = "stands right in a list or a dict";
    let wrong = match &body.slots[into].name {
        Some(name) => {
            let message = format!("`{name}` is a name for what {place}, and this stands by itself");
            Diagnostic::new(Kind::Type, line.span, message)
                .or("give each a name of its own", format!("other_{name} = ..."))
        }

        None => {
            let message = format!("this either {place}, or stands by itself");
            Diagnostic::new(Kind::Type, line.span, message)
        }
    };
    Some(wrong.or("let the list have pointers", format!("list[{ty}]")))
}

/// Says that an operation would have the things of a list in a second one.
fn twice(body: &Body, slot: Slot, line: &Line) -> Diagnostic {
    let ty = &body.slots[slot].ty;
    let name = said(body, slot).map(|(name, _)| name);
    let what = name.as_ref().map_or_else(|| "a list".to_owned(), |name| format!("`{name}`"));
    let message = format!("this would have what stands right in {what} in another place, too");
    let wrong = Diagnostic::new(Kind::Type, line.span, message);

    let name = name.unwrap_or_else(|| "xs".to_owned());
    let (copies, pointers) = match ty {
        Type::Dict(key, item) => (
            format!("{{key: clone(one) for key, one in {name}.items()}}"),
            format!("dict[{key}, {}]", item.held()),
        ),

        Type::List(item) => {
            (format!("[clone(one) for one in {name}]"), format!("list[{}]", item.held()))
        }
        _ => return wrong,
    };
    wrong.or("make copies first", copies).or("let it have pointers", pointers)
}

/// Says that a parameter is only lent.
fn refused(body: &Body, slot: Slot, span: Span) -> Diagnostic {
    let name = body.slots[slot].name.as_deref().unwrap_or_default();
    let message = format!("`{name}` is a `view`, which is only lent here, and this would keep it");
    Diagnostic::new(Kind::Type, span, message)
        .or("keep one of your own", format!("own = clone({name})"))
        .or("take the object itself", format!("{name}: {}", body.slots[slot].ty))
}
