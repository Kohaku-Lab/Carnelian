//! Whether each word that a program writes about an object holds, by what its steps do.
//!
//! Nothing here guesses what a program means. An object is the same one wherever it goes, and what is
//! asked is only where one may come from:
//! - `owners`: whose a value may be, itself or something in it
//! - `flow`: how that goes from step to step, along every way through a function
//! - `captures`: when a live function would see a new value for a name
//! - `calls`: what a call gives, keeps and changes
//! - `choosing`: how each thing is had, by its words or by what its steps show
//! - `reach`: which types a value of a type can hold
//! - `kinds`: what may stand where a program names a class above others, or a trait
//! - `held`: how each thing is had, and how it goes to a step that uses it
//! - `lent`: what a function only borrows from its caller
//! - `moves`: which things that stand right in others get another place
//! - `errors`: errors that change while something else has them
//! - `refused`: what is said where a word does not hold
//! - `together`: what calls that run at the same time may reach, and what may go to another
//!   thread

mod calls;
mod captures;
mod choosing;
mod errors;
mod flow;
mod held;
mod kinds;
mod lent;
mod moves;
mod owners;
mod reach;
mod refused;
#[cfg(test)]
mod tests;
mod together;

pub use choosing::{
    backwards, effects, homes, operation, too_long, with_edits, AllEffects, From, Graph, Uses, Want,
};
pub use held::{Held, Homes, Kind as Home, Layer, Opened};

use std::collections::{BTreeMap, BTreeSet};

use crate::diagnostics::{self, Diagnostic, Kind};
use crate::homes::calls::{giving_more, stands_for, stands_in, unknown, Above};
use crate::homes::flow::Flow;
use crate::program::{Expr, ExprKind, Function, Program, Stmt};
use crate::source::{SourceFile, Span};
use crate::steps::{cancellable, for_views, Body};

pub use calls::{above, Summary};
pub use lent::{doubles, keeps_when_equal, Lends};
pub use moves::may_move;
pub use reach::{is_behind, is_object, Reach};
pub use refused::unknown as more;

/// A callback whose current inputs are available only to its direct calls.
fn cannot_pass(name: &str, input: &str, span: Span) -> Diagnostic {
    let message =
        format!("cannot yet pass `{name}` to another function because `{input}` gets a new value");
    Diagnostic::new(Kind::Type, span, message)
}

/// What functions do with what they get, by their names.
pub type Summaries = BTreeMap<String, Summary>;

/// What methods of other files do that run where one of this file is called, by the names of these.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Below {
    pub summaries: Vec<(String, Summary)>,
    pub lends: Vec<(String, BTreeSet<usize>)>,
}

/// Everything that changes something which its first line does not say it changes. A function in which
/// something is wrong already, at one of the places `wrong`, is not looked at. With it comes what each
/// function only borrows. `far` is about the functions of other files, and `below` about their methods that may run
/// in place of those here.
pub fn check(
    program: &mut Program,
    file: &SourceFile,
    wrong: &[Span],
    far: &Summaries,
    below: &Below,
) -> (Vec<Diagnostic>, Lends, Summaries) {
    let reach = Reach::new(program);
    for one in program.functions_mut().filter(|one| can_analyze(one, wrong)) {
        lent::choose_walks(one, &reach);
    }
    let above: Above = program
        .all_functions()
        .map(|(one, class)| (name_of(&one.name, class), above(program, one, class)))
        .filter(|(_, above)| !above.is_empty())
        .collect();

    let (mut bodies, mut unsupported) = steps_of(program, wrong);
    if wrong.is_empty() && unsupported.is_empty() && together::has_jobs(&bodies) {
        let first = settled(far, &bodies, &above, below, &reach);
        let lends = lent::lends(program, &bodies, &above, &below.lends, &first);
        let errors = together::specialize(program, &reach, &bodies, &first, lends);
        if !errors.is_empty() {
            return (errors, Lends::new(), first);
        }
        (bodies, unsupported) = steps_of(program, wrong);
    }

    let mut summaries = settled(far, &bodies, &above, below, &reach);
    if captures::check(program, &bodies, (&summaries, &reach), file, &mut unsupported) {
        let (again, more) = steps_of(program, wrong);
        bodies = again;
        unsupported.extend(more);
        summaries = settled(far, &bodies, &above, below, &reach);
    }

    cancellable(&bodies, &mut program.needs);
    side_by_side(program, &reach, &bodies, &mut unsupported);
    let mut found = changed(&bodies, &reach, &summaries, file);
    if !found.is_empty() {
        because(&mut found, far, &bodies, &above, &reach, file);
    }

    // No word in the first line would let an enum change.
    let (in_enums, fixed) = lent::fixed(program, &bodies);
    let found = found.into_iter().filter(|one| fixed.iter().all(|other| other.span != one.span));
    let found: Vec<Diagnostic> = found.chain(fixed.iter().cloned()).collect();

    let lends = lent::lends(program, &bodies, &above, &below.lends, &summaries);
    let lent = lent::wrong(program, &in_enums, &bodies, &reach, &summaries, &lends);
    let cells = lent::cells(program, file, &bodies, &lends, &reach);
    program.moved = moves::moved(&summaries);
    let errors = errors::changes(program, file, &bodies, &reach);
    let found = found.into_iter().chain(lent).chain(cells).chain(unsupported).chain(errors);
    program.more = unknown(program, (&summaries, far), &lends);
    (found.collect(), lends, summaries)
}

/// What the functions change without saying so, by what is known of those that they call.
fn changed(
    bodies: &[(String, Body)],
    reach: &Reach,
    summaries: &Summaries,
    file: &SourceFile,
) -> Vec<Diagnostic> {
    bodies
        .iter()
        .flat_map(|(_, body)| {
            let mut flow = Flow::new(body, reach, summaries);
            flow.file = Some(file);
            flow.go().1
        })
        .collect()
}

/// Adds to each of these the method because of which it is wrong, where that runs in place of the one that is called.
fn because(
    found: &mut [Diagnostic],
    far: &Summaries,
    bodies: &[(String, Body)],
    above: &Above,
    reach: &Reach,
    file: &SourceFile,
) {
    let with = |above: &Above| settled(far, bodies, above, &Below::default(), reach);
    let alone = with(&Vec::new());
    let more = giving_more(&alone, above);
    if more.is_empty() {
        return;
    }

    let before = changed(bodies, reach, &alone, file);
    for one in more {
        let name = one.0.clone();
        let now = changed(bodies, reach, &with(&vec![one]), file);
        for wrong in found.iter_mut().filter(|one| now.contains(one) && !before.contains(one)) {
            wrong.message += &format!(". `{name}` gives it, and may run here");
        }
    }
}

/// The steps of each function by its name, and what has none yet.
fn steps_of(program: &Program, wrong: &[Span]) -> (Vec<(String, Body)>, Vec<Diagnostic>) {
    let (mut bodies, mut unsupported) = (Vec::new(), Vec::new());
    for (one, class) in program.all_functions() {
        let name = name_of(&one.name, class);
        if !can_analyze(one, wrong) {
            continue;
        }

        match for_views(one, true) {
            Ok(body) => bodies.push((name, body)),
            Err(missing) => unsupported.extend(missing.into_iter().map(|part| match part.passed {
                Some((function, input)) => {
                    cannot_pass(&one.vars[function].name, &one.vars[input].name, part.span)
                }
                None => diagnostics::missing(part.what, part.span),
            })),
        }
    }
    (bodies, unsupported)
}

/// What calls that run at the same time ask of a program, and what they cannot do.
fn side_by_side(
    program: &mut Program,
    reach: &Reach,
    bodies: &[(String, Body)],
    unsupported: &mut Vec<Diagnostic>,
) {
    together::causes(program, reach, bodies);
    together::contexts(program, bodies, unsupported);
    together::callbacks(program, reach, bodies, unsupported);

    for (name, body) in bodies {
        if together::crosses(&body.lines) {
            program.thread_bounds.insert(name.clone());
        }
        together::check(program, reach, body, &body.lines, unsupported);
    }
}

/// What a function does depends on those that it calls, until nothing new is found.
fn settled(
    far: &Summaries,
    bodies: &[(String, Body)],
    above: &Above,
    below: &Below,
    reach: &Reach,
) -> Summaries {
    let mut summaries = far.clone();
    loop {
        let mut next = summaries.clone();
        for (name, body) in bodies {
            let mut summary = Flow::new(body, reach, &summaries).go().0;
            summary.identities = lent::identities(body, &summaries);
            // The first pass establishes all local names, including implementations of traits.
            if summaries.contains_key(name) {
                summary.retained = captures::retained(body, reach, &summaries);
            }
            next.entry(name.clone()).or_default().joins(&summary);
        }

        for (name, above) in above {
            stands_in(&mut next, name, above);
        }
        for (name, own) in &below.summaries {
            stands_for(&mut next, name, own);
        }

        if next == summaries {
            return next;
        }
        summaries = next;
    }
}

/// A complete body needs the same ownership decisions even when another function has errors.
fn can_analyze(one: &Function, wrong: &[Span]) -> bool {
    wrong.is_empty() || !(wrong.iter().any(|at| is_in(*at, one)) || incomplete(&one.body))
}

/// A failed import can leave a broken value in a function with no local diagnostic.
fn incomplete(lines: &[Stmt]) -> bool {
    /// Whether a value or one of its inputs could not be checked.
    fn broken(value: &Expr) -> bool {
        matches!(value.kind, ExprKind::Broken) || value.children().into_iter().any(broken)
    }
    lines.iter().any(|line| {
        line.values().into_iter().any(broken) || line.blocks().into_iter().any(incomplete)
    })
}

/// Whether a place is in a function.
fn is_in(at: Span, function: &Function) -> bool {
    let end = function.body.last().map_or(function.span.end, |last| last.span.end);
    function.span.start <= at.start && at.start <= end
}

/// A function by its name and that of the class it belongs to.
pub fn name_of(function: &str, class: Option<&str>) -> String {
    match class {
        Some(class) => format!("{class}.{function}"),
        None => function.to_owned(),
    }
}
