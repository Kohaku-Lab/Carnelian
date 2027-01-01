//! Stored callbacks that must be safe to keep on a different thread.

use std::collections::BTreeSet;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::Reach;
use crate::imports::Shape;
use crate::program::Program;
use crate::steps::{Body, Does, Line, Make, Slot, Step, Way};
use crate::types::Type;

/// Notes the callbacks that have to be safe on another thread, and refuses those that cannot be.
pub fn callbacks(
    program: &mut Program,
    reach: &Reach,
    bodies: &[(String, Body)],
    out: &mut Vec<Diagnostic>,
) {
    for (name, body) in bodies {
        handlers(program, &body.lines);
        super::overlap::transfers_to_tasks(body, out);
        each(&body.lines, &mut |line, slot| {
            if body.slots[slot].kind == crate::steps::Kind::Retained {
                check_direct(reach, body, &body.lines, slot, out);
                return;
            }

            let mut slots = BTreeSet::new();
            if let Some(producer) = origin(reach, body, slot, &mut slots) {
                if producer.is_empty() || specialize(program, reach, bodies, producer) {
                    program.threaded.entry(name.clone()).or_default().extend(slots);
                    return;
                }
            }

            let text = "cannot send this stored function across threads; write a lambda here";
            out.push(Diagnostic::new(Kind::Type, line.span, text));
        });
    }
    super::handlers::check(program, reach, bodies, out);
}

/// The private owned entry points requested by registrations in these lines.
fn handlers(program: &mut Program, lines: &[Line]) {
    for line in lines {
        if let Step::Call { does: Does::Crate(call), .. } = &line.step {
            if let crate::program::RustName::Handler(_, handler) = &call.name {
                let mut entry = format!("__crn_route_{handler}");
                while program.functions.iter().any(|f| f.name == entry) {
                    entry.push('_');
                }
                program.handlers.insert(handler.clone(), entry);
            }
        }

        for inner in line.step.below() {
            handlers(program, inner);
        }
    }
}

/// The captures and return value of a direct callback must travel as safely as a worker's.
fn check_direct(reach: &Reach, body: &Body, lines: &[Line], slot: Slot, out: &mut Vec<Diagnostic>) {
    for line in lines {
        if let Step::Make { into, what: Make::Closure { captures, gives, .. } } = &line.step {
            if *into == slot {
                let bad = captures.iter().find_map(|&i| {
                    let kept = &body.slots[i];
                    super::local(reach, &kept.ty, kept.is_own)
                });

                if let Some(ty) = bad.or_else(|| super::local(reach, gives, false)) {
                    let message =
                        format!("`{ty}` cannot cross threads here; pass a number or text instead");
                    out.push(Diagnostic::new(Kind::Type, line.span, message));
                }
                return;
            }
        }

        for below in line.step.below() {
            check_direct(reach, body, below, slot, out);
        }
    }
}

/// Notes a version of a function whose callback can go to another thread.
fn specialize(program: &mut Program, reach: &Reach, bodies: &[(String, Body)], name: &str) -> bool {
    if program.threaded_makers.contains_key(name) {
        return true;
    }
    let Some(one) = program.functions.iter().find(|one| one.name == name) else { return false };
    if !one.generics.is_empty() || !one.decorators.is_empty() || !one.raises.is_empty() {
        return false;
    }

    let Some((_, body)) = bodies.iter().find(|(called, _)| called == name) else { return false };
    let Some(last) = body.lines.last() else { return false };
    let Step::Leave { to: Way::Caller, with: Some(slot) } = last.step else { return false };
    let mut slots = BTreeSet::new();
    if origin(reach, body, slot, &mut slots) != Some("") {
        return false;
    }

    let mut helper = format!("_thread_{name}");
    while program.functions.iter().any(|one| one.name == helper) {
        helper.push('_');
    }
    program.threaded.insert(helper.clone(), slots);
    program.threaded_makers.insert(name.to_owned(), helper);
    true
}

/// The function that made a callback. It is empty for a closure in the same body.
fn origin<'a>(
    reach: &Reach,
    body: &'a Body,
    mut slot: Slot,
    slots: &mut BTreeSet<Slot>,
) -> Option<&'a str> {
    while slots.insert(slot) && !body.slots[slot].changes {
        let source = body.lines.iter().find(|line| match &line.step {
            Step::Make { into, .. } | Step::Name { into, .. } => *into == slot,
            Step::Call { into, .. } => *into == Some(slot),
            _ => false,
        })?;

        match &source.step {
            Step::Name { place, .. } if place.path.is_empty() => slot = place.root,
            Step::Call { does: Does::Function { name, .. }, .. } => return Some(name),
            Step::Make { what: Make::Closure { captures, .. }, .. } => {
                let safe = captures.iter().all(|&i| {
                    let ty = &body.slots[i].ty;
                    let unknown = |ty: &Type| matches!(ty, Type::Rust(_) | Type::Param(_));
                    !ty.has(&unknown) && super::local(reach, ty, false).is_none()
                });

                return safe.then_some("");
            }
            _ => return None,
        }
    }
    None
}

/// Visits every function value that may run on another thread.
fn each(lines: &[Line], visit: &mut impl FnMut(&Line, Slot)) {
    inside(lines, false, visit);
}

/// The same in these lines. With `sent`, they run on a worker themselves.
fn inside(lines: &[Line], sent: bool, visit: &mut impl FnMut(&Line, Slot)) {
    for line in lines {
        let group =
            matches!(line.step, Step::Batch { .. } | Step::Together(_)) && !line.step.waits();
        for below in line.step.below() {
            if group && matches!(line.step, Step::Together(_)) {
                inside(&below[..below.len().saturating_sub(1)], true, visit);
                inside(&below[below.len().saturating_sub(1)..], false, visit);
            } else {
                inside(below, sent || group, visit);
            }
        }

        let (does, args) = match &line.step {
            Step::Call { does, args, .. } | Step::Try { does, args, .. } => (does, args),
            _ => continue,
        };
        if sent && matches!(does, Does::Value(_)) {
            visit(line, args[0]);
        }

        let Does::Crate(call) = does.itself() else { continue };
        let inputs = args.iter().skip(usize::from(call.of.is_some()));
        for (&slot, take) in inputs.zip(&call.takes) {
            let Shape::Function(one) = take else { continue };
            if one.bounds.is_static && (one.bounds.send || one.bounds.sync) {
                visit(line, slot);
            }
        }
    }
}
