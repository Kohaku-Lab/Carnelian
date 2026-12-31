//! Which slots name the view and which name a cell of the view.

use crate::contracts::Use;
use crate::homes::lent::holding::copied;
use crate::homes::lent::saying::said;
use crate::homes::lent::views::stored;
use crate::homes::lent::Lends;
use crate::homes::From;
use crate::homes::{Uses, Want};
use crate::program::CellView;
use crate::source::SourceFile;
use crate::steps::{Body, Does, Line, Link, Slot, Step};
use crate::types::builtins::Method;

/// The uses of one collection, including local names for the items it owns.
pub fn origins(body: &Body, lines: &[&Line], view: &mut CellView) {
    view.collections.insert(view.id.2);
    loop {
        let before = view.collections.len() + view.items.len();
        for line in lines {
            match &line.step {
                Step::Name { into, place } if place.path.is_empty() => {
                    alias(view, place.root, *into);
                }
                Step::Call { into: Some(slot), does: Does::Holds, args } => {
                    alias(view, args[0], *slot)
                }

                Step::Put { place, from } if place.path.is_empty() => {
                    alias(view, *from, place.root)
                }

                Step::Name { into, place } if view.collections.contains(&place.root) => {
                    if matches!(place.path.as_slice(), [Link::Item(_) | Link::Key(_)]) {
                        view.items.insert(*into);
                    }
                }

                Step::Call { does: Does::MovesAll, args, .. }
                    if view.collections.contains(&args[0]) =>
                {
                    view.collections.insert(args[1]);
                }

                Step::Call { into: Some(slot), does: Does::Part(Method::Pop), args }
                    if view.collections.contains(&args[0]) =>
                {
                    view.items.insert(*slot);
                }
                _ => {}
            }
        }

        if before == view.collections.len() + view.items.len() {
            break;
        }
    }

    mutations(body, lines, view);
    view.moves = lines.iter().any(|line| moves(body, &line.step, view));
}

/// Whether this step may move or replace an existing item of a borrowed collection.
fn moves(body: &Body, step: &Step, view: &CellView) -> bool {
    match step {
        Step::Rust(_) => true,
        Step::Put { place, .. } => !place.path.is_empty() && view.collections.contains(&place.root),
        Step::Call { does, args, into } | Step::Try { does, args, into, .. } => {
            let receiver = args.first().is_some_and(|slot| view.collections.contains(slot));
            receiver
                && crate::homes::operation(body, does, args, *into)
                    .is_some_and(|row| row.moves != crate::contracts::Moves::Nothing)
        }
        _ => false,
    }
}

/// The cells needed for writing rather than reading.
fn mutations(body: &Body, lines: &[&Line], view: &mut CellView) {
    let mut changes = std::collections::BTreeSet::new();
    for line in lines {
        if let Step::Call { does, args, .. } | Step::Try { does, args, .. } = &line.step {
            changes.extend(
                does.changes().iter().map(|&i| args[i]).filter(|slot| view.items.contains(slot)),
            );
        }

        for (slot, want) in Uses::of(body, &line.step).wants {
            if want == Want::Use(Use::Change) && view.items.contains(&slot) {
                changes.insert(slot);
            }
        }
    }

    for line in lines.iter().rev() {
        if let Step::Name { into, place } = &line.step {
            if changes.contains(into) && place.path.is_empty() {
                changes.insert(place.root);
            }
        }
    }
    view.changes = changes;
}

/// A new local name for a collection or one of its cells.
fn alias(view: &mut CellView, from: Slot, into: Slot) {
    if view.collections.contains(&from) {
        view.collections.insert(into);
    }
    if view.items.contains(&from) {
        view.items.insert(into);
    }
}

/// The same escape rule as for a name already known to stand inside an owner.
pub fn retained(
    body: &Body,
    lines: &[&Line],
    view: &mut CellView,
    file: &SourceFile,
    lends: &Lends,
) {
    let stays = |does: &Does, at: usize| {
        let known = does.name().and_then(|name| lends.get(&name));
        does.views().contains(&at) || known.is_some_and(|all| all.contains(&at))
    };

    let fills = lines.iter().flat_map(|line| Uses::of(body, &line.step).fills);
    let fresh: std::collections::BTreeSet<_> = fills
        .filter(|(slot, from)| *from == From::New && body.slots[*slot].name.is_none())
        .map(|(slot, _)| slot)
        .collect();

    for line in lines {
        let kept = stored(body, &line.step, &stays);
        let mut item = kept.into_iter().find(|one| view.items.contains(one));

        if let Some(slot) = put(&line.step, view) {
            if fresh.contains(&slot) && !view.generic {
                view.fresh.insert(slot);
            } else {
                item = Some(slot);
            }
        }

        match &line.step {
            Step::Rust(_) => item = Some(view.id.2),
            Step::Call { does, args, into } | Step::Try { does, args, into, .. } => {
                if let Some(&slot) = args.iter().find(|slot| view.collections.contains(slot)) {
                    if copied(body, *into, does, args, slot)
                        || matches!(does, Does::Part(Method::PopItem))
                    {
                        item = Some(slot);
                    }
                }

                if matches!(does, Does::Await(_) | Does::Value | Does::Crate(_)) {
                    item = args
                        .iter()
                        .find(|one| view.items.contains(one) || view.collections.contains(one))
                        .copied();
                }
            }
            _ => {}
        }

        if let Some(slot) = item {
            let expression = said(body, slot).map_or_else(|| "...".to_owned(), |one| one.0);
            view.kept = Some((view.id.1.clone(), file.place(line.span.start).line, expression));
            break;
        }
    }
}

/// A new item that must have only the destination for an owner.
fn put(step: &Step, view: &CellView) -> Option<Slot> {
    let (of, value) = match step {
        Step::Put { place, from } if !place.path.is_empty() => (place.root, *from),
        Step::Call { does: Does::Part(Method::Append | Method::Insert), args, .. } => {
            (args[0], *args.last()?)
        }
        _ => return None,
    };
    view.collections.contains(&of).then_some(value)
}
