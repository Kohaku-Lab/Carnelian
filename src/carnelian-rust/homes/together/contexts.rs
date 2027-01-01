//! Errors that may meet while leaving the scopes of a function.

use std::collections::BTreeSet;

use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Exit, Program};
use crate::source::Span;
use crate::steps::{Body, Line, Make, Slot, Step, Way};

/// Joins the possible earlier errors of each cleanup with its other locality constraints.
pub fn contexts(program: &mut Program, bodies: &[(String, Body)], found: &mut Vec<Diagnostic>) {
    for (_, body) in bodies {
        for slot in &body.slots {
            if let crate::steps::Kind::Error(errors) = &slot.kind {
                for name in errors {
                    register(program, name);
                }
            }
            if let Some(name) = slot.ty.key() {
                register(program, name);
            }
        }

        visit(program, body, &body.lines, found);
    }
    program.needs.parse_history |= program.causes.edges.contains_key("ParseError");
    program.causes.settle();
    program.needs.local_parse |= program.causes.local.contains_key("ParseError");
    let local = program.causes.edges.keys().any(|name| program.causes.local.contains_key(name));
    program.needs.local_history |= local;
    program.needs.recorded |= program.causes.records();
}

/// Built-in error families carry the entire local history of a cleanup.
fn register(program: &mut Program, name: &str) {
    if let Some(family) = crate::types::builtins::family(name) {
        program.causes.local.insert(name.to_owned(), family.to_owned());
        program.causes.edges.entry(name.to_owned()).or_default();
    }
}

/// The error at one exit, after handling all catches inside these lines.
fn errors(body: &Body, lines: &[Line], out: &mut Vec<(String, Span)>, catches: &mut Vec<usize>) {
    for line in lines {
        match &line.step {
            Step::Make { what: Make::Closure { .. }, .. } => continue,
            Step::Leave { to: Way::Failed(exit), with: Some(slot) } => {
                if matches!(exit, Exit::Try(n) if catches.contains(n)) {
                    continue;
                }
                out.extend(names(body, *slot).into_iter().map(|name| (name, line.span)));
            }

            Step::Catch { number, body: inner, handlers } => {
                catches.push(*number);
                errors(body, inner, out, catches);
                catches.pop();
                for handler in handlers {
                    errors(body, &handler.body, out, catches);
                }
                continue;
            }
            _ => {}
        }

        for block in line.step.below() {
            errors(body, block, out, catches);
        }
    }
}

/// The error classes in a failure slot or the value of a `raise`.
fn names(body: &Body, slot: Slot) -> Vec<String> {
    let kept = &body.slots[slot];
    match &kept.kind {
        crate::steps::Kind::Error(names) => names.clone(),
        _ => kept.ty.key().map(str::to_owned).into_iter().collect(),
    }
}

/// A branch that closes during cancellation can receive an error from any sibling.
fn concurrent(program: &mut Program, body: &Body, jobs: &[Line], rows: bool) {
    let mut cancelled = BTreeSet::new();
    let mut earlier = BTreeSet::new();
    let mut origins = BTreeSet::new();

    for job in jobs {
        let does = match &job.step {
            Step::Try { error, does, .. } => {
                earlier.extend(names(body, *error));
                origins.insert(job.number);
                does
            }
            Step::Call { does, .. } => does,
            _ => continue,
        };

        if !job.step.waits() {
            continue;
        }
        if let Some(key) = does.itself().name() {
            if let Some(errors) = program.cleanup.get(&key) {
                cancelled.extend(errors.iter().cloned().map(|error| (job.number, error)));
            }
        }
    }

    for (at, error) in &cancelled {
        let peer = rows || origins.iter().any(|other| other != at);
        let others = cancelled.iter().filter(|(other, _)| rows || other != at);
        let mut previous = if peer { earlier.clone() } else { BTreeSet::new() };
        previous.extend(others.map(|(_, other)| other.clone()));

        if previous.is_empty() {
            continue;
        }
        if error == "IoError" {
            program.causes.before_io.extend(previous);
        } else if error == "ParseError" || program.causes.edges.contains_key(error) {
            program.causes.edges.entry(error.clone()).or_default().extend(previous);
        }
    }
}

/// Every error from the body of this scope can be linked to a failure in its cleanup.
fn visit(program: &mut Program, body: &Body, lines: &[Line], found: &mut Vec<Diagnostic>) {
    for line in lines {
        for block in line.step.below() {
            visit(program, body, block, found);
        }
        match &line.step {
            Step::Together(jobs) | Step::Batch { work: jobs, waits: true, .. } => {
                concurrent(program, body, jobs, matches!(line.step, Step::Batch { .. }));
                continue;
            }
            _ => {}
        }

        let Step::Scope { body: inside, closes, .. } = &line.step else { continue };
        let mut later = Vec::new();
        errors(body, closes, &mut later, &mut vec![]);
        if later.is_empty() {
            continue;
        }

        let mut before = Vec::new();
        errors(body, inside, &mut before, &mut vec![]);
        if before.is_empty() {
            continue;
        }
        program.needs.contexts = true;
        let earlier = before.into_iter().map(|(name, _)| name).collect::<BTreeSet<_>>();

        for (name, span) in later {
            if name == "IoError" {
                program.causes.before_io.extend(earlier.iter().cloned());
                continue;
            }
            if name == "ParseError" || program.causes.edges.contains_key(&name) {
                program.causes.edges.entry(name).or_default().extend(earlier.iter().cloned());
                continue;
            }

            let message = format!("`{name}` cannot keep an earlier error when cleanup fails");
            let wrong = Diagnostic::new(Kind::Error, span, message);
            found.push(wrong.or("raise a class of your own", "or raise CloseError(...)"));
        }
    }
}
