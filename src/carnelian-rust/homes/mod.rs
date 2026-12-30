//! Whether each word that a program writes about an object holds, by what its steps do.
//!
//! Nothing here guesses what a program means. An object is the same one wherever it goes, and what is
//! asked is only where one may come from:
//! - `owners`: whose a value may be, itself or something in it
//! - `flow`: how that goes from step to step, along every way through a function
//! - `state`: what is known at one line, and what changes about it
//! - `calls`: what a call gives, keeps and changes
//! - `choosing`: how each thing is had, by its words or by what its steps show
//! - `reach`: which types a value of a type can hold
//! - `held`: how each thing is had, and how it goes to a step that uses it
//! - `lent`: what a function only borrows from its caller
//! - `refused`: what is said where a word does not hold

mod calls;
mod choosing;
mod flow;
mod held;
mod lent;
mod owners;
mod reach;
mod refused;
mod state;

pub use choosing::{
    backwards, effects, homes, operation, text, with_edits, AllEffects, From, Graph, Uses, Want,
};
pub use held::{Held, Homes, Kind as Home, Layer, Opened};

use std::collections::BTreeMap;

use crate::diagnostics::{Diagnostic, Kind};
use crate::homes::calls::{above, stands_in, unknown, Above};
use crate::homes::flow::Flow;
use crate::homes::lent::kept;
use crate::program::{Function, Program};
use crate::source::Span;
use crate::steps::{steps, Body};

pub use calls::Summary;
pub use lent::{doubles, Lends};
pub use reach::{is_behind, is_object, Reach};

/// A callback whose current inputs are available only to its direct calls.
fn cannot_pass(name: &str, input: &str, span: Span) -> Diagnostic {
    let message =
        format!("cannot yet pass `{name}` to another function because `{input}` gets a new value");
    Diagnostic::new(Kind::Type, span, message)
}

/// What functions do with what they get, by their names.
pub type Summaries = BTreeMap<String, Summary>;

/// Everything that changes something which its first line does not say it changes. A function in which
/// something is wrong already, at one of the places `wrong`, is not looked at. With it comes what each
/// function only borrows. `far` is about the functions of other files.
pub fn check(
    program: &Program,
    wrong: &[Span],
    far: &Summaries,
) -> (Vec<Diagnostic>, Lends, Summaries) {
    let reach = Reach::new(program);
    let mut unsupported = Vec::new();
    let mut bodies = Vec::new();
    for (one, class) in program.all_functions() {
        if wrong.iter().any(|at| is_in(*at, one)) {
            continue;
        }

        match steps(one) {
            Ok(body) => bodies.push((name_of(&one.name, class), body)),
            Err(missing) => unsupported.extend(missing.into_iter().map(|part| match part.passed {
                Some((function, input)) => {
                    cannot_pass(&one.vars[function].name, &one.vars[input].name, part.span)
                }
                None => crate::diagnostics::missing(part.what, part.span),
            })),
        }
    }

    let above: Above = program
        .all_functions()
        .map(|(one, class)| (name_of(&one.name, class), above(program, one, class)))
        .filter(|(_, above)| !above.is_empty())
        .collect();

    // What a function does depends on those that it calls, until nothing new is found.
    let mut summaries = far.clone();
    loop {
        let mut next = summaries.clone();
        for (name, body) in &bodies {
            let summary = Flow::new(body, &reach, &summaries).go().0;
            next.entry(name.clone()).or_default().joins(&summary);
        }
        for (name, above) in &above {
            stands_in(&mut next, name, above);
        }

        if next == summaries {
            break;
        }
        summaries = next;
    }

    let found = bodies.iter().flat_map(|(_, body)| Flow::new(body, &reach, &summaries).go().1);
    let lends = lent::lends(program, &bodies, &above);
    let views = bodies.iter().flat_map(|(_, body)| kept(body, &lends));
    let found = found.chain(views).chain(unsupported);
    let found = found.chain(unknown(program, &summaries, far)).collect();
    (found, lends, summaries)
}

/// Whether a place is in a function.
fn is_in(at: Span, function: &Function) -> bool {
    let end = function.body.last().map_or(function.span.end, |last| last.span.end);
    function.span.start <= at.start && at.start <= end
}

/// How every function of a program has its things, with its name and its steps.
pub fn all(program: &Program) -> Vec<(String, Body, Homes)> {
    let reach = Reach::new(program);
    let bodies = program
        .all_functions()
        .filter_map(|(one, class)| Some((name_of(&one.name, class), steps(one).ok()?)));
    let bodies: Vec<_> = bodies.collect();

    let all = effects(&bodies, &reach);
    let decided = bodies.into_iter().map(|(name, body)| {
        let homes = homes(&body, &reach, &all);
        (name, body, homes)
    });
    decided.collect()
}

/// A function by its name and that of the class it belongs to.
pub fn name_of(function: &str, class: Option<&str>) -> String {
    match class {
        Some(class) => format!("{class}.{function}"),
        None => function.to_owned(),
    }
}
