//! What is inside of a step.

use crate::steps::{Does, Line, Link, Make, Place, Slot, Step, Way};
use crate::types::builtins::{Function, Method};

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

    /// The same blocks, to add lines to them.
    pub fn below_mut(&mut self) -> Vec<&mut Vec<Line>> {
        match self {
            Step::Try { failed: only, .. }
            | Step::Open { no: only, .. }
            | Step::Loop { body: only, .. }
            | Step::Make { what: Make::Closure { body: only, .. }, .. } => vec![only],

            Step::Choose { yes, no, .. } => vec![yes, no],
            Step::Scope { body, closes, .. } => vec![body, closes],
            Step::Catch { body, handlers, .. } => {
                std::iter::once(body).chain(handlers.iter_mut().map(|one| &mut one.body)).collect()
            }
            _ => Vec::new(),
        }
    }

    /// The slots that the step itself names, without those of the blocks below it.
    pub fn slots(&self) -> Vec<Slot> {
        let around = |place: &Place| {
            let on_the_way = place.path.iter().filter_map(|link| match link {
                Link::Item(at) | Link::Key(at) => Some(*at),
                _ => None,
            });
            std::iter::once(place.root).chain(on_the_way).collect::<Vec<_>>()
        };

        match self {
            Step::Make { into, what } => [vec![*into], what.parts()].concat(),
            Step::Name { into: one, place } | Step::Put { place, from: one } => {
                [vec![*one], around(place)].concat()
            }
            Step::Call { into, args, .. } => args.iter().chain(into).copied().collect(),
            Step::Try { into, args, error, .. } => {
                args.iter().chain(into).chain([error]).copied().collect()
            }

            Step::Choose { on, .. } => vec![*on],
            Step::Open { on, parts, .. } => parts.iter().flatten().chain([on]).copied().collect(),
            Step::Catch { handlers, .. } => handlers.iter().map(|one| one.into).collect(),
            Step::Leave { with, .. } => with.iter().copied().collect(),
            Step::Loop { .. } | Step::Scope { .. } | Step::Rust(_) => Vec::new(),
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
    /// The function of the program that it is about, with the class it belongs to.
    pub fn name(&self) -> Option<String> {
        match self.itself() {
            Does::Function { name, .. } => Some(name.clone()),
            Does::Method { class, name, .. } | Does::Static { class, name, .. } => {
                Some(format!("{class}.{name}"))
            }
            _ => None,
        }
    }

    /// The places of the arguments that such a function says it only borrows.
    pub fn views(&self) -> &[usize] {
        match self.itself() {
            Does::Function { views, .. }
            | Does::Method { views, .. }
            | Does::Static { views, .. } => views,
            _ => &[],
        }
    }

    /// What is done, whether or not it has to be waited for.
    pub fn itself(&self) -> &Does {
        match self {
            Does::Await(one) => one,
            one => one,
        }
    }
}

impl Does {
    /// Whether the result has things of a list that is an argument, or a list gets those of another one.
    pub fn doubles_parts(&self) -> bool {
        match self {
            Does::Part(method) => !matches!(
                method,
                Method::Append
                    | Method::Insert
                    | Method::Pop
                    | Method::Clear
                    | Method::Reverse
                    | Method::Remove
                    | Method::Count
                    | Method::Index
            ),

            Does::Builtin(function) => !matches!(
                function,
                Function::Len | Function::Print | Function::Str | Function::Repr | Function::Sum
            ),
            Does::Join | Does::Repeat | Does::Slice { .. } | Does::PutSlice { .. } => true,
            Does::Items | Does::Options(_) => true,
            _ => false,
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
