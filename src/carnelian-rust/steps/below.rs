//! What is inside of a step.

use crate::steps::{Does, Line, Make, Step};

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

impl Does {
    /// What is done, whether or not it has to be waited for.
    pub fn itself(&self) -> &Does {
        match self {
            Does::Await(one) => one,
            one => one,
        }
    }
}
