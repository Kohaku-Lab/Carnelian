//! What is inside of a step.

use crate::steps::{Does, Kept, Line, Link, Make, Place, Slot, Step, Way};

/// Calls that may fail during a row, excluding handlers and nested workers.
pub fn row_failures<'a>(work: &'a [Line], found: &mut Vec<&'a Line>) {
    for line in work {
        match &line.step {
            Step::Try { .. } => found.push(line),
            Step::Choose { yes, no, .. } => {
                row_failures(yes, found);
                row_failures(no, found);
            }
            _ => {}
        }
    }
}

impl Step {
    /// Whether this waits: a call, a group whose calls do, or a comprehension that does.
    pub fn waits(&self) -> bool {
        match self {
            Step::Call { does, .. } | Step::Try { does, .. } => {
                matches!(does, Does::Await(_)) || matches!(does, Does::Crate(one) if one.is_async)
            }
            Step::Together(lines) => lines.first().is_some_and(|one| one.step.waits()),
            Step::Batch { waits, .. } => *waits,
            _ => false,
        }
    }

    /// The leaving that may happen here without being written: a wait or a `yield` that is cancelled.
    pub fn cancelled(&self) -> Option<Step> {
        let pauses = matches!(self, Step::Begin | Step::Suspend(_)) || self.waits();
        pauses.then_some(Step::Leave { to: Way::Cancelled, with: None })
    }

    /// The argument of a call at a place.
    pub fn arg(&self, at: usize) -> Option<Slot> {
        match self {
            Step::Call { args, .. } | Step::Try { args, .. } => args.get(at).copied(),
            _ => None,
        }
    }

    /// The blocks right below this step.
    pub fn below(&self) -> Vec<&[Line]> {
        match self {
            Step::Batch { work: only, .. }
            | Step::Together(only)
            | Step::Try { failed: only, .. }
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
            Step::Batch { work: only, .. }
            | Step::Together(only)
            | Step::Try { failed: only, .. }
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

            Step::Batch { input, params, into, .. } => {
                [vec![*input, *into], params.clone()].concat()
            }
            Step::Begin => Vec::new(),
            Step::Choose { on, .. } | Step::Suspend(on) => vec![*on],
            Step::Open { on, parts, .. } => parts.iter().flatten().chain([on]).copied().collect(),
            Step::Catch { handlers, .. } => handlers.iter().map(|one| one.into).collect(),
            Step::Leave { with, .. } => with.iter().copied().collect(),
            Step::Together(_) | Step::Loop { .. } | Step::Scope { .. } | Step::Rust(_) => {
                Vec::new()
            }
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
pub fn goes_to(lines: &[Line], way: Way) -> bool {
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

    /// The places of the arguments that are only lent to such a function.
    pub fn views(&self) -> &[usize] {
        match self.itself() {
            Does::Function { views, .. }
            | Does::Method { views, .. }
            | Does::Static { views, .. } => views,
            _ => &[],
        }
    }

    /// Callback argument zero follows the function itself in an invocation.
    pub fn invoking(ty: &crate::types::Type) -> Self {
        let crate::types::Type::Function(sig) = ty else { return Self::Value(Vec::new()) };
        let changed = sig.takes.iter().enumerate().filter_map(|(i, p)| p.mutable.then_some(i + 1));
        Self::Value(changed.collect())
    }

    /// The places of the arguments that such a function says it changes.
    pub fn changes(&self) -> &[usize] {
        match self.itself() {
            Does::Value(changes)
            | Does::Function { changes, .. }
            | Does::Method { changes, .. }
            | Does::Static { changes, .. } => changes,
            _ => &[],
        }
    }

    /// What is done, whether or not it has to be waited for.
    pub fn itself(&self) -> &Does {
        match self {
            Does::Await(one) | Does::Deferred(one, ..) => one,
            one => one,
        }
    }
}

impl Make {
    /// The slots that something new is made of.
    pub fn parts(&self) -> Vec<Slot> {
        match self {
            Make::Some(one) => vec![*one],
            Make::Tuple(all) | Make::List(all) | Make::Fixed(all) | Make::Set(all) => all.clone(),

            Make::Object { fields: all, .. } | Make::Variant { parts: all, .. } => all.clone(),
            Make::Dict(entries) => entries.iter().flat_map(|(key, value)| [*key, *value]).collect(),
            Make::Closure { captures, .. } => captures.clone(),
            _ => Vec::new(),
        }
    }
}

/// The parameter that a slot is, or that it has the name of because the function begins by taking it.
pub fn param_of(slots: &[Kept], slot: Slot) -> Option<Slot> {
    let kept = &slots[slot];
    if kept.given.is_some() {
        return Some(slot);
    }
    kept.name.as_ref()?;
    slots
        .iter()
        .position(|one| one.given.is_some() && one.name == kept.name && one.site == kept.site)
}
