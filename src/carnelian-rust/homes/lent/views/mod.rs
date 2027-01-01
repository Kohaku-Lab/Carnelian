//! What a function only borrows stays with whoever lent it.

pub mod identity;
pub mod originals;
mod sequences;
pub mod walks;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::lent::holding::{doubled, held};
use crate::homes::lent::parts::fixed::Fixed;
use crate::homes::lent::saying::{collection, param, said};
use crate::homes::lent::Lends;
use crate::homes::Summaries;
use crate::program::Mode;
use crate::steps::{param_of, Body, Does, Kept, Line, Slot, Step};
use crate::types::Type;

/// Everything that keeps a `view` for longer than the function runs, or lends it twice at once, and what
/// would let something that stands in a list be somewhere else, too.
pub fn kept(body: &Body, lends: &Lends, fixed: &Fixed, summaries: &Summaries) -> Vec<Diagnostic> {
    let mut found = sequences::wrong(body);
    let matters =
        |slot: &Kept| slot.is_view || slot.is_own || slot.is_part || slot.ty.has_own_parts();
    if body.slots.iter().any(matters) {
        lines((body, fixed), &body.lines, lends, summaries, &mut found);
    }
    found
}

/// Goes through these lines and the blocks below them.
fn lines(
    (body, fixed): (&Body, &Fixed),
    all: &[Line],
    lends: &Lends,
    summaries: &Summaries,
    found: &mut Vec<Diagnostic>,
) {
    for line in all {
        if let Some(wrong) = identity::wrong(body, line, summaries) {
            found.push(wrong);
            continue;
        }

        // A function that only uses a thing while it runs may have it from anywhere.
        let stays = |does: &Does, at: usize| {
            let known = does.name().and_then(|name| lends.get(&name));
            does.views().contains(&at) || known.is_some_and(|all| all.contains(&at))
        };

        let all = held(body, &line.step, &|does, at| {
            let ty = line.step.arg(at).map(|slot| &body.slots[slot].ty);
            does.views().contains(&at)
                || matches!(ty, Some(Type::Class(..) | Type::Rust(_))) && stays(does, at)
        });
        let views = all
            .into_iter()
            .filter(|slot| body.slots[*slot].is_view && !only_names(body, &line.step, *slot));
        found.extend(views.map(|slot| refused(body, slot, line)));

        if let Step::Call { into, does, args } = &line.step {
            found.extend(doubled(body, *into, does, args).map(|slot| twice(body, slot, line)));
        }

        found.extend(both(body, line, fixed));
        let parts = moved(body, &line.step, &stays);
        found.extend(parts.into_iter().map(|slot| taken(body, slot, line, fixed.get(&slot))));
        line.step
            .below()
            .into_iter()
            .for_each(|below| lines((body, fixed), below, lends, summaries, found));
    }
}

/// Whether a step only gives something a name. A parameter has one already, and only keeps that.
fn only_names(body: &Body, step: &Step, slot: Slot) -> bool {
    let Step::Name { into, .. } = step else { return false };
    param(body, slot).is_none() || param_of(&body.slots, *into).is_some()
}

/// The names of what stands in a list that a step would give another place. Another name for it is none.
fn moved(body: &Body, step: &Step, stays: &dyn Fn(&Does, usize) -> bool) -> Vec<Slot> {
    stored(body, step, stays).into_iter().filter(|slot| body.slots[*slot].is_part).collect()
}

/// The slots that are kept beyond a local binding.
pub(super) fn stored(body: &Body, step: &Step, stays: &dyn Fn(&Does, usize) -> bool) -> Vec<Slot> {
    match step {
        Step::Name { .. } => Vec::new(),
        Step::Put { place, .. } if place.path.is_empty() => Vec::new(),
        step => held(body, step, stays),
    }
}

/// Says that something stands in a list or an enum, and nowhere else.
pub(super) fn taken(
    body: &Body,
    slot: Slot,
    line: &Line,
    within: Option<&(String, String)>,
) -> Diagnostic {
    let (name, span) = said(body, slot).unwrap_or_else(|| ("...".to_owned(), None));
    let what = if name == "..." { "this".to_owned() } else { format!("`{name}`") };
    let who = match &line.step {
        Step::Call { does, .. } | Step::Try { does, .. } => does.name(),
        _ => None,
    };

    let field = name.rsplit_once('.').map(|(_, field)| field).filter(|one| !one.ends_with(']'));
    let place = match (within, field) {
        (Some((of, _)), _) => format!("a `{of}`"),
        (None, Some(_)) => "another object".to_owned(),
        (None, None) => "a list or a dict".to_owned(),
    };

    let message = match who.as_deref().and_then(|who| who.rsplit(['.', ':']).next()) {
        Some(who) => {
            format!("{what} stands right in {place}, and `{who}` would keep it elsewhere, too")
        }
        None => format!("{what} stands right in {place}, and cannot be elsewhere, too"),
    };
    let wrong = Diagnostic::new(Kind::Type, span.unwrap_or(line.span), message);

    if let Some((_, variant)) = within {
        return wrong
            .or("put a copy there", format!("clone({name})"))
            .or("let the enum have a pointer", variant.clone());
    }

    let ty = &body.slots[slot].ty;
    let source = collection(body, slot).map(|root| &body.slots[root].ty);
    let (means, write) = match (field, source) {
        (Some(field), _) => ("let it have a pointer", format!("{field}: {ty}")),
        (_, Some(Type::Dict(key, _))) => {
            ("let the dict have pointers", format!("dict[{key}, {ty}]"))
        }
        _ => ("let the list have pointers", format!("list[{ty}]")),
    };

    // Whoever gets a copy would change that, and not what stands in the list.
    match line.step {
        Step::Leave { .. } => wrong.or("give its number", "-> int".to_owned()),
        _ => wrong.or("put a copy there", format!("clone({name})")),
    }
    .or(means, write)
}

/// Says that a name for something that stands in a list or an enum would be one for something else, too.
fn both(body: &Body, line: &Line, fixed: &Fixed) -> Option<Diagnostic> {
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
    let within = fixed.get(&into);
    let place = within.map_or_else(|| "a list or a dict".to_owned(), |(of, _)| format!("a `{of}`"));
    let place = format!("stands right in {place}");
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
    Some(match within {
        Some((_, variant)) => wrong.or("let the enum have a pointer", variant.clone()),
        None => wrong.or("let the list have pointers", format!("list[{ty}]")),
    })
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

/// Says that something is only lent.
fn refused(body: &Body, slot: Slot, line: &Line) -> Diagnostic {
    if body.slots[slot].sequence_of.is_some() {
        return sequences::borrowed(body, slot, line);
    }
    let span = line.span;
    let Some((name, _)) = said(body, slot) else {
        let message = "this is only lent here, and would be kept";
        return Diagnostic::new(Kind::Type, span, message).or("keep a copy", "clone(...)");
    };

    let message = format!("`{name}` is a `view`, which is only lent here, and this would keep it");
    let wrong = Diagnostic::new(Kind::Type, span, message);

    let ty = &body.slots[slot].ty;
    if matches!(line.step, Step::Leave { .. }) && ty.template_item().is_some() {
        return wrong
            .or("take the original template", format!("{name}: {ty}"))
            .or("or return a separate copy", format!("-> {ty}: return clone({name})"));
    }

    // A name for a part can be that of one part only.
    if let (Step::Put { place, .. }, true) = (&line.step, body.slots[slot].is_part) {
        if let (true, Some(other)) = (place.path.is_empty(), &body.slots[place.root].name) {
            return wrong.or("give each a name of its own", format!("other_{other} = {name}"));
        }
    }
    let wrong = wrong.or("keep one of your own", format!("own = clone({name})"));

    // Only a parameter can be taken in another way.
    let Some(of) = param(body, slot) else { return wrong };
    let word = if body.slots[of].given == Some(Mode::Mutable) { "mutable " } else { "" };
    wrong.or("take the object itself", format!("{word}{name}: {}", body.slots[of].ty))
}
