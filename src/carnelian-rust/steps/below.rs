//! What is inside of a step.

use crate::steps::{Does, Line, Make, Slot, Step, Way};

impl Step {
    /// The blocks right below this step.
    pub fn below(&self) -> Vec<&[Line]> {
        match self {
            Step::Try { failed: only, .. }
            | Step::Open { no: only, .. }
            | Step::Loop { body: only, .. }
            | Step::Make { what: Make::Closure { body: only, .. }, .. } => vec![only],

            Step::Choose { yes, no, .. } => vec![yes, no],
            Step::Scope { body, closes, .. } => vec![body, closes],
            Step::Catch { body, handlers, .. } => {
                let caught = handlers.iter().map(|one| one.body.as_slice());
                std::iter::once(body.as_slice()).chain(caught).collect()
            }
            _ => Vec::new(),
        }
    }
}

/// Whether no path reaches the end of these lines.
pub fn ends(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { .. } | Step::Rust(_) => true,
        Step::Choose { yes, no, .. } => ends(yes) && ends(no),
        Step::Loop { way, body } => !goes_to(body, Way::Behind(*way)),

        Step::Scope { way, body, closes } => {
            ends(closes) || ends(body) && !goes_to(body, Way::Behind(*way))
        }
        Step::Catch { body, handlers, .. } => {
            ends(body) && handlers.iter().all(|one| ends(&one.body))
        }
        _ => false,
    })
}

/// Whether a step in these lines goes to this destination.
pub(super) fn goes_to(lines: &[Line], way: Way) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { to, .. } => *to == way,
        step => step.below().into_iter().any(|lines| goes_to(lines, way)),
    })
}

impl Does {
    /// What is done, whether or not it has to be waited for.
    pub fn itself(&self) -> &Does {
        match self {
            Does::Await(one) => one,
            one => one,
        }
    }
}

impl Make {
    /// The slots that something new is made of.
    pub fn parts(&self) -> Vec<Slot> {
        match self {
            Make::Some(one) => vec![*one],
            Make::Tuple(all) | Make::List(all) | Make::Set(all) => all.clone(),
            Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => all.clone(),
            Make::Dict(entries) => entries.iter().flat_map(|(key, value)| [*key, *value]).collect(),
            Make::Closure { captures, .. } => captures.clone(),
            _ => Vec::new(),
        }
    }
}
