//! Calls that run at the same time.
//!
//! - `threads`: calls without `await`, each on a thread but the last
//! - `group`: calls with `await`, all on the thread of the caller
//! - `batch`: a comprehension whose items are worked out at the same time
//! - `errors`: what a row of it gives where one of its calls fails
//! - `cancel`: how a function that waits is told to stop
//! - `cleanup`, `draining`: errors of closing in a group, and in the rows of a comprehension

mod batch;
mod cancel;
mod cleanup;
mod draining;
mod errors;
mod group;
mod threads;

use std::collections::{BTreeSet, HashMap};

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::homes::name_of;
use crate::program::Program;
use crate::steps::{Line, Slot};

/// The group state of the function being written.
#[derive(Default)]
pub(super) struct Jobs {
    /// The slots of callbacks that can go to another thread.
    pub threaded: BTreeSet<Slot>,
    /// Whether a group can cancel the function.
    pub cooperative: bool,
    /// Whether the lines at hand close a scope, where a cancellation does not reach.
    pub shielded: bool,
    /// Whether they are those of a row of a comprehension.
    pub row: bool,
    /// The case for the error of each call in a row, by its line.
    pub tags: HashMap<usize, String>,
    pub scope: Option<(String, String, String)>,
    pub joined: HashMap<usize, String>,
    /// Successful waits that have not yet crossed the crate boundary.
    pub resumed: HashMap<usize, String>,
}

impl Jobs {
    /// The state for a function, with its callbacks that can cross threads.
    pub fn new(program: &Program, name: &str, class: Option<&str>) -> Self {
        let threaded = program.threaded.get(&name_of(name, class)).cloned().unwrap_or_default();
        Self { threaded, ..Self::default() }
    }
}

/// The parts of a group expression, with ordinary expressions for its inputs and calls.
type Parts = Vec<Result<String, Expr>>;

impl<'a> Plain<'a> {
    /// The values returned by all the jobs, followed by normal handling in source order.
    pub fn together(&mut self, jobs: &'a [Line], before: &mut Vec<Stmt>) -> Vec<Stmt> {
        let (span, number) = (self.span, self.number);
        let mut names = Vec::new();
        let mut calls = Vec::new();
        let mut prepared = Vec::new();
        let waits = jobs.first().is_some_and(|first| first.step.waits());

        for job in jobs {
            (self.span, self.number) = (job.span, job.number);
            let name = self.names.fresh(&format!("result_{}", job.number));
            let mut call = if waits { self.pending_call(job) } else { self.made(job) };
            if !waits {
                self.literals(job, &mut call, before);
            }

            self.prepare(&mut call, &mut prepared, waits);
            calls.push(call);
            if !waits {
                self.jobs.joined.insert(job.number, name.clone());
            }
            names.push(name);
        }

        (self.span, self.number) = (span, number);
        if !waits {
            return self.threads(jobs, calls, prepared, names);
        }
        let mut parts = Vec::new();
        self.waiting_group(jobs, calls, &mut parts);

        let name = format!("({},)", names.join(", "));
        let value = Some(Expr::block(prepared, Expr::Written(parts)));
        let mut out = vec![self.at_hand(StmtKind::Let { mutable: false, name, ty: None, value })];
        out.extend(self.completed(jobs, &names));
        out
    }

    /// The receiver and argument values held by the caller until all jobs finish.
    fn prepare(&mut self, call: &mut Expr, parts: &mut Vec<Stmt>, waits: bool) {
        let args = match call {
            Expr::Await(inner) => return self.prepare(inner, parts, waits),
            Expr::Call { args, .. } | Expr::Help { args, .. } | Expr::Format { args, .. } => args,
            Expr::Method { on, args, .. } | Expr::Invoke { function: on, args } => {
                if matches!(**on, Expr::Name(_)) {
                    **on = on.as_ref().clone().borrow();
                }
                self.prepared(on, parts);
                args
            }
            _ => return,
        };

        for arg in args {
            if waits || !direct(arg) {
                self.prepared(arg, parts);
            }
        }
    }

    /// A prepared argument, including any guard that a temporary borrow keeps alive.
    fn prepared(&mut self, arg: &mut Expr, parts: &mut Vec<Stmt>) {
        let name = self.names.fresh(&format!("input_{}", parts.len() + 1));
        let value = Some(std::mem::replace(arg, Expr::Name(name.clone())));
        parts.push(self.at_hand(StmtKind::Let { name, mutable: false, ty: None, value }));
    }
}

/// A literal, name, or plain loan needs no work before starting the group.
fn direct(arg: &Expr) -> bool {
    match arg {
        Expr::Int(_)
        | Expr::Bool(_)
        | Expr::Float(_)
        | Expr::Text(_)
        | Expr::Bytes(_)
        | Expr::Name(_) => true,
        Expr::Borrow(of) | Expr::BorrowMut(of) => matches!(**of, Expr::Name(_)),
        _ => false,
    }
}
