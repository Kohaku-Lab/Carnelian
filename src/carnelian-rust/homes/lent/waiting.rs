//! What is lent to a function that waits, while others can change it.

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::homes;
use crate::homes::held::{Kind as Home, Layer};
use crate::homes::lent::saying::said;
use crate::homes::{effects, is_object, Reach, Summaries};
use crate::steps::{Body, Does, Line, Slot, Step};

/// A call that is waited for, with what it gets.
type Wait<'a> = (&'a Line, &'a Does, &'a [Slot]);

/// Every `view` of something behind a pointer that would last while a function waits. It asks how each thing
/// is had, so that this is the same as in the Rust.
pub fn waits(bodies: &[(String, Body)], reach: &Reach, summaries: &Summaries) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut all = None;

    for (_, body) in bodies {
        let mut calls = Vec::new();
        collect(&body.lines, &mut calls);
        if calls.is_empty() {
            continue;
        }

        let all = all.get_or_insert_with(|| effects(bodies, reach));
        let kinds = homes(body, reach, all).kinds;
        for (line, does, args) in calls {
            let lent = does.views().iter().filter_map(|at| Some((*at, *args.get(*at)?)));
            let mut lent =
                lent.filter(|(_, slot)| is_object(&body.slots[*slot].ty) && is_open(kinds[*slot]));
            found.extend(lent.next().map(|one| refused(body, line, does, one, summaries)));
        }
    }
    found
}

/// The calls that wait and only borrow something.
fn collect<'a>(lines: &'a [Line], calls: &mut Vec<Wait<'a>>) {
    for line in lines {
        if let Step::Call { does, args, .. } | Step::Try { does, args, .. } = &line.step {
            if matches!(does, Does::Await(_)) && !does.views().is_empty() {
                calls.push((line, does, args));
            }
        }
        line.step.below().into_iter().for_each(|below| collect(below, calls));
    }
}

/// Whether others can reach a thing that is had like this.
fn is_open(kind: Home) -> bool {
    matches!(
        kind,
        Home::Shared | Home::Item | Home::View(Layer::Pointer) | Home::Change(Layer::Pointer)
    )
}

/// Says what is lent, and what does not need that.
fn refused(
    body: &Body,
    line: &Line,
    does: &Does,
    (at, slot): (usize, Slot),
    summaries: &Summaries,
) -> Diagnostic {
    let (text, _) = said(body, slot).unwrap_or_else(|| ("...".to_owned(), None));
    let what = if text == "..." { "this".to_owned() } else { format!("`{text}`") };
    let called = does.name().unwrap_or_default();
    let who = called.rsplit(['.', ':']).next().unwrap_or_default();
    let who = if who.is_empty() { "the call".to_owned() } else { format!("`{who}`") };
    let message =
        format!("others may change {what} while {who} waits, which only has a `view` of it");
    let wrong = Diagnostic::new(Kind::Type, line.span, message);

    // A change of a copy would be lost.
    let is_changed = does.changes().contains(&at);
    let wrong = match is_changed || text == "..." {
        true => wrong,
        false => wrong.or("give a copy", format!("clone({text})")),
    };

    let name = summaries.get(&called).and_then(|summary| summary.names.get(at));
    let Some(name) = name.filter(|name| *name != "self") else { return wrong };
    let word = if is_changed { "mutable " } else { "" };
    wrong.or("take it without `view`", format!("{word}{name}: {}", body.slots[slot].ty.bare()))
}
