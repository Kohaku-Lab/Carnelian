//! What cannot change, because something else has it, too.

use crate::check::original_error;
use crate::contracts::Use;
use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::choosing::{Uses, Want};
use crate::homes::errors::lines::Lines;
use crate::homes::errors::same::{as_above, errors, projection, Same};
use crate::homes::reach::Reach;
use crate::homes::{effects, homes, Held, Homes};
use crate::program::{Ask, Lacking, Program};
use crate::source::SourceFile;
use crate::steps::{Body, Make, Slot, Step};
use crate::types::Type;

/// The changes of errors that something else has. What a function keeps and raises, and what it changes, is noted for
/// the other ones.
pub fn changes(
    program: &mut Program,
    file: &SourceFile,
    bodies: &[(String, Body)],
    reach: &Reach,
) -> Vec<Diagnostic> {
    let mut found = Vec::new();
    let mut all = None;
    for (_, body) in bodies {
        let lines = Lines::new(&body.lines);
        originals(body, &lines, &mut found, || {
            homes(body, reach, all.get_or_insert_with(|| effects(bodies, reach)))
        });

        for one in errors(body, &lines, reach) {
            let all =
                one.changed.iter().filter_map(|change| refused(file, body, &lines, &one, *change));
            found.extend(all);
            note(program, file, body, &lines, &one);
        }
    }
    found
}

/// Uses of a borrowed payload that require an owned value, including an optional value.
fn originals(
    body: &Body,
    lines: &Lines,
    found: &mut Vec<Diagnostic>,
    mut choose: impl FnMut() -> Homes,
) {
    let mut chosen = None;
    let mut borrowed = vec![false; body.slots.len()];
    for line in &lines.all {
        if let Some((_, into)) = projection(body, &line.step) {
            borrowed[into] = true;
        }

        if let Step::Make { what: Make::Some(slot), .. } = &line.step {
            let payload = borrowed[*slot];
            let Some(wrong) = original_error(&body.slots[*slot].ty, line.span, payload) else {
                continue;
            };

            let plan = chosen.get_or_insert_with(&mut choose);
            let held = plan.held[line.number][0].1;
            let borrowed = matches!(held, Held::Borrow | Held::BorrowMut | Held::Copy);
            if payload || plan.guests[*slot] || borrowed {
                found.push(wrong);
            }
            continue;
        }

        for (slot, want) in Uses::of(body, &line.step).wants {
            if !borrowed[slot] {
                continue;
            }

            match want {
                Want::Use(Use::Keep | Use::Take | Use::Reuse) => {}
                Want::Name(into) if matches!(body.slots[into].ty, Type::Maybe(_)) => {}
                Want::Name(into) => {
                    borrowed[into] = true;
                    continue;
                }
                _ => continue,
            }
            found.extend(original_error(&body.slots[slot].ty, line.span, true));
        }
    }
}

/// What is said of a change that something else would not see.
fn refused(
    file: &SourceFile,
    body: &Body,
    lines: &Lines,
    one: &Same,
    (slot, at): (Slot, usize),
) -> Option<Diagnostic> {
    let is_before = |line: &&usize| lines.is_before(**line, at, &one.begins);
    let (name, span) = (name(body, one, slot), lines.all[at].span);

    if one.copied.iter().any(|line| is_before(&line)) {
        let message = format!("{name} is in something else, too, which would not see the change");
        let wrong = Diagnostic::new(Kind::Type, span, message);
        return Some(wrong.or("change it where an `except` gets it", "except ... as e:"));
    }

    // Nobody can look at it and change it in one call.
    if one.used.iter().filter(|(_, line)| *line == at).count() > 1 {
        let message = format!("{name} goes to this twice, and changes meanwhile");
        let copy = format!("clone({})", name.trim_matches('`'));
        return Some(Diagnostic::new(Kind::Type, span, message).or("give a copy", copy));
    }

    if let Some(wrong) = other_class(body, lines, one, slot) {
        return Some(Diagnostic { span, ..wrong });
    }

    let kept = one.kept.iter().find(is_before).copied();
    let kept = lines.all[kept.or_else(|| other_name(body, lines, one, (slot, at)))?].span;
    let line = file.line(file.place(kept.start).line).trim().to_owned();
    let message = format!("something else has {name} already, and would not see the change");
    Some(Diagnostic::new(Kind::Type, span, message).or("change it before that", line))
}

/// What is said where a function changes the one above, which it gets, and nobody here has that.
fn other_class(body: &Body, lines: &Lines, one: &Same, slot: Slot) -> Option<Diagnostic> {
    let (_, line) = one
        .named
        .iter()
        .find(|(named, line)| *named == slot && as_above(&lines.all[*line].step).is_some())?;
    if body.slots[slot].name.is_some() {
        return None;
    }

    let (ty, given) = (&body.slots[slot].ty, given(body, one, slot));
    let name = name(body, one, slot);
    let message = format!("this changes {ty}, and {name} is {given}, which would not see that");

    let wrong = Diagnostic::new(Kind::Type, lines.all[*line].span, message);
    let wrong = wrong.or("catch it as that", format!("except {ty} as e:"));
    Some(wrong.or("or let the function take it", format!("mutable ...: {given}")))
}

/// The line that gives it another name, where one of the two is used after the other one changed.
fn other_name(body: &Body, lines: &Lines, one: &Same, (slot, at): (Slot, usize)) -> Option<usize> {
    let mut alias = lines.all.iter().filter_map(|line| projection(body, &line.step));
    let root = alias.find(|(_, into)| *into == slot).map(|(root, _)| root);
    let is_used = |other: Slot| {
        if Some(other) == root {
            return false;
        }
        let mut later = one.used.iter().filter(|(used, _)| *used == other);
        later.any(|(_, line)| *line != at && lines.is_before(at, *line, &one.begins))
    };

    let is_there = |other: Slot| {
        let mut named = one.named.iter().filter(|(named, _)| *named == other);
        body.slots[other].given.is_some()
            || named.any(|(_, line)| lines.is_before(*line, at, &one.begins))
    };

    one.slots.iter().find(|other| **other != slot && is_there(**other) && is_used(**other))?;
    one.named.iter().map(|(_, line)| *line).filter(|line| *line < at).max()
}

/// Notes for the other functions that this one keeps an error that it raises, or changes one that it got.
fn note(program: &mut Program, file: &SourceFile, body: &Body, lines: &Lines, one: &Same) {
    let Some(class) = one.slots.iter().find_map(|slot| body.slots[*slot].ty.key()) else { return };
    if crate::types::builtins::family(class).is_some() {
        return;
    }
    let top = program.top_of(class).map_or(class, |top| top.path.as_str()).to_owned();

    let goes_on = |kept: &&usize| {
        one.raised.iter().any(|raised| lines.is_before(**kept, *raised, &one.begins))
    };
    if let Some(kept) = one.kept.iter().find(goes_on) {
        let span = lines.all[*kept].span;
        let field = name(body, one, one.slots[0]).trim_matches('`').to_owned();
        let ask = Ask::Changed;
        program.asks.lacking.push(Lacking { class: top.clone(), field, ask, span });
    }

    if let Some((_, at)) = one.changed.first().filter(|_| !one.begins.is_empty()) {
        let line = file.place(lines.all[*at].span.start).line;
        program.asks.wanted.entry((top, Ask::Changed)).or_insert(line);
    }
}

/// The class of the error that stands in the place of another one here.
fn given(body: &Body, one: &Same, slot: Slot) -> String {
    let ty = &body.slots[slot].ty;
    let mut all = one.slots.iter().map(|other| &body.slots[*other].ty);
    all.find(|other| *other != ty).unwrap_or(ty).to_string()
}

/// What the program calls an error.
fn name(body: &Body, one: &Same, slot: Slot) -> String {
    let all = std::iter::once(&slot).chain(&one.slots);
    let named = all.filter_map(|slot| body.slots[*slot].name.clone());
    named.into_iter().next().map_or_else(|| "this".to_owned(), |name| format!("`{name}`"))
}
