//! What calls that run at the same time may reach.
//!
//! - `batch`: the inputs, results and captures of a comprehension
//! - `callbacks`: function values that run on another thread
//! - `causes`: errors that hold something which stays on one thread
//! - `contexts`: errors that meet another one while scopes are closed
//! - `overlap`: two jobs that reach the same thing

mod batch;
mod callbacks;
mod causes;
mod contexts;
mod handlers;
mod overlap;
mod workers;

pub use workers::{has_jobs, specialize};

pub use batch::crosses;
pub use callbacks::callbacks;
pub use causes::causes;
pub use contexts::contexts;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::{is_object, Reach};
use crate::program::Program;
use crate::steps::{Body, Does, Line, Slot, Step};
use crate::types::Type;

/// The first handle in what crosses a thread boundary, if any.
fn local(reach: &Reach, ty: &Type, direct: bool) -> Option<Type> {
    let mut todo = vec![(ty.clone(), direct)];
    let mut seen = Vec::new();
    while let Some((ty, direct)) = todo.pop() {
        let value = direct || matches!(ty, Type::Own(_));
        if (!value && is_object(&ty))
            || matches!(ty, Type::Iterator(_) | Type::Function(_) | Type::Any(..))
        {
            return Some(ty);
        }

        if !seen.contains(&ty) {
            let items = reach.exactly(&ty);
            let inside = value && matches!(ty.held(), Type::Maybe(_));
            todo.extend(items.into_iter().map(|part| (part, inside)));
            seen.push(ty);
        }
    }
    None
}

/// Refuses what jobs may not have in common, and what may not go to the thread of one.
pub fn check(
    program: &Program,
    reach: &Reach,
    body: &Body,
    lines: &[Line],
    out: &mut Vec<Diagnostic>,
) {
    for (at, line) in lines.iter().enumerate() {
        if let Step::Batch { .. } = &line.step {
            out.extend(batch::blocked(program, reach, body, line));
        }

        if let Step::Together(jobs) = &line.step {
            out.extend(overlap::conflict(body, jobs, &lines[..at]));
            for job in jobs.iter().rev().skip(1).rev() {
                let (into, does, args) = match &job.step {
                    Step::Call { into, does, args } | Step::Try { into, does, args, .. } => {
                        (into, does, args)
                    }
                    _ => continue,
                };
                if job.step.waits() {
                    continue;
                }

                if let Some(text) = causes::blocked(program, body, &job.step) {
                    out.push(Diagnostic::new(Kind::Type, job.span, text));
                }
                if let Some(text) = inputs(program, reach, body, does, args) {
                    out.push(Diagnostic::new(Kind::Type, job.span, text));
                }

                if let Some(slot) = into.map(|i| &body.slots[i]) {
                    if let Some(bad) = local(reach, &slot.ty, slot.is_own) {
                        let text = format!("`{bad}` in this result cannot cross threads; return an owned value or a number");
                        out.push(Diagnostic::new(Kind::Type, job.span, text));
                    }
                }
            }
        }
        for below in line.step.below() {
            check(program, reach, body, below, out);
        }
    }
}

/// What is said of the first argument that cannot cross threads.
fn inputs(
    program: &Program,
    reach: &Reach,
    body: &Body,
    does: &Does,
    args: &[Slot],
) -> Option<String> {
    let name = match does {
        Does::Function { name, .. } | Does::Static { name, .. } | Does::Method { name, .. } => name,
        _ => "this call",
    };

    for (at, &i) in args.iter().enumerate() {
        let slot = &body.slots[i];
        if matches!(does, Does::Value(_)) && at == 0 {
            continue;
        }

        let value = does.views().contains(&at) || slot.is_own;
        let Some(bad) = local(reach, &slot.ty, value) else { continue };

        let repair = if matches!(does, Does::Method { .. }) && at == 0 {
            "call this method before starting the workers, or pass just the data it needs".into()
        } else if !value && local(reach, &slot.ty, true).is_none() {
            let function = program.functions.iter().find(|one| one.name == name);
            let name = function.and_then(|one| one.worker_of.as_deref()).unwrap_or(name);
            let param = function.and_then(|one| one.params.get(at));
            let arg = param.map_or("value", |one| one.name.as_str());
            format!("in `{name}`, write `{arg}: view {}`", slot.ty)
        } else {
            "pass a number or text instead".into()
        };

        return Some(format!("`{bad}` cannot cross threads here; {repair}"));
    }
    None
}
