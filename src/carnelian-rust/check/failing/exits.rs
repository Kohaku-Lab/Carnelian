//! Where an error goes, and what is known on the way there.

use crate::check::checker::Checker;
use crate::check::flow::State;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::Exit;
use crate::source::Span;
use crate::types::said;

/// A `try`, while its lines are read.
pub struct Catching {
    pub number: usize,
    /// The errors that one of its `except` is for.
    pub catches: Vec<String>,
    /// Whether one of them is for every error.
    pub catches_all: bool,
    /// An unbound catch-all that does not pass the error on, even as a cause.
    pub ignores_error: bool,
    /// Whether an error at hand comes to it. One in an `except` or the `else` does not.
    pub is_open: bool,
    pub has_finally: bool,

    /// The errors that came, each once.
    pub came: Vec<String>,
    /// The concrete instantiation of each generic crate error reaching this block.
    pub concrete: Vec<(String, crate::types::Type)>,
    /// What is known where one of them is raised.
    pub exits: Vec<State>,
    /// What is known where the program leaves the `try` without its end.
    pub leaving: Vec<State>,

    /// How many variables, loops and things to go through there were before it.
    pub vars: usize,
    pub loops: usize,
}

impl Checker {
    /// Where these errors go that are raised at `span`. When they go to several places, or to a caller
    /// who does not know of them, that is said.
    pub fn exit_for(&mut self, errors: &[String], span: Span) -> Exit {
        for at in (0..self.tries.len()).rev().filter(|at| self.tries[*at].is_open) {
            let one = &self.tries[at];
            let may_be = |error: &&String| {
                one.catches_all || one.catches.iter().any(|name| self.may_meet(name, error))
            };
            let caught: Vec<&String> = errors.iter().filter(may_be).collect();
            if caught.is_empty() {
                continue;
            }

            // One that is only for some kinds of an error leaves the others.
            let is_whole = |error: &&&String| {
                one.catches_all || one.catches.iter().any(|name| self.covers(name, error))
            };
            let part = caught.iter().find(|error| !is_whole(error)).map(|error| (*error).clone());

            if let Some(other) = errors.iter().find(|error| !caught.contains(error)) {
                let (first, other) = (said(caught[0]), said(other));
                let message = format!("`{first}` is caught below, and `{other}` is not");
                let wrong = Diagnostic::new(Kind::Error, span, message);
                self.found.push(wrong.or("say what happens then", format!("except {other}:")));
            } else if let Some(error) = part {
                self.covers_a_part(at, &error, span);
            }
            return self.comes_to(at, errors);
        }

        errors.iter().for_each(|error| self.goes_on(error, span));
        self.leaves(0);
        Exit::Caller
    }

    /// Says that the `except` lines of a `try` are only for some kinds of an error.
    fn covers_a_part(&mut self, at: usize, error: &str, span: Span) {
        let below = self.tries[at].catches.iter().find(|name| self.covers(error, name));
        let (below, error) = (said(below.map_or(error, String::as_str)), said(error));
        let message = format!("`{below}` does not cover every `{error}`");
        let wrong = Diagnostic::new(Kind::Error, span, message);
        self.found.push(wrong.or("say what happens to the others", format!("except {error}:")));
    }

    /// Notes that these errors come to the `try` at this place.
    fn comes_to(&mut self, at: usize, errors: &[String]) -> Exit {
        let state = self.state_at(at);
        let one = &mut self.tries[at];
        for error in errors {
            if !one.came.contains(error) {
                one.came.push(error.clone());
            }
        }

        one.exits.push(state);
        let number = one.number;
        self.leaves(at + 1);
        Exit::Try(number)
    }

    /// Notes that the program leaves every `try` from this place on, and does what stands behind
    /// `finally` on the way.
    pub fn leaves(&mut self, from: usize) {
        for at in from..self.tries.len() {
            if self.tries[at].has_finally {
                let state = self.state_at(at);
                self.tries[at].leaving.push(state);
            }
        }
    }

    /// Notes the same for a `break` or a `continue`, which stays in the loop around it.
    pub fn leaves_in_loop(&mut self) {
        let loops = self.loops.len();
        let from = self.tries.iter().position(|one| one.loops >= loops);
        self.leaves(from.unwrap_or(self.tries.len()));
    }

    /// What is known here, without what is only there inside of the `try` at this place.
    pub fn state_at(&self, at: usize) -> State {
        let one = &self.tries[at];
        let mut state = self.state.clone();

        state.cut(one.vars);
        state
    }
}
