//! Independent calls with a single point of return.

mod batch;
mod cancel;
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
    pub threaded: BTreeSet<Slot>,
    pub cooperative: bool,
    pub shielded: bool,
    pub row: bool,
    pub joined: HashMap<usize, String>,
}

impl Jobs {
    /// Which stored callbacks have a representation that can cross threads.
    pub fn new(program: &Program, name: &str, class: Option<&str>) -> Self {
        let threaded = program.threaded.get(&name_of(name, class)).cloned().unwrap_or_default();
        Self { threaded, ..Self::default() }
    }
}

/// The parts of a group expression, with ordinary expressions for its inputs and calls.
type Parts = Vec<Result<String, Expr>>;

impl<'a> Plain<'a> {
    /// The values returned by all the jobs, followed by normal handling in source order.
    pub fn together(&mut self, jobs: &'a [Line]) -> Vec<Stmt> {
        let (span, number) = (self.span, self.number);
        let mut names = Vec::new();
        let mut calls = Vec::new();
        let mut prepared = Vec::new();
        let mut parts = Vec::new();

        for job in jobs {
            (self.span, self.number) = (job.span, job.number);
            let name = self.names.fresh("joined");
            let mut call = self.made(job);
            self.prepare(&mut call, &mut prepared);
            calls.push(call);
            self.jobs.joined.insert(job.number, name.clone());
            names.push(name);
        }

        (self.span, self.number) = (span, number);
        let waits = jobs.first().is_some_and(|first| first.step.waits());
        if waits {
            self.waiting_group(jobs, calls, &mut parts);
        } else {
            self.threads(jobs, calls, &mut parts);
        }

        let name = format!("({},)", names.join(", "));
        let value = Some(Expr::block(prepared, Expr::Written(parts)));
        let mut out = vec![self.at_hand(StmtKind::Let { mutable: false, name, ty: None, value })];
        if waits {
            out.extend(self.completed(jobs, &names));
        } else {
            out.extend(self.lines(jobs));
        }
        out
    }

    /// The receiver and argument values held by the caller until all jobs finish.
    fn prepare(&mut self, call: &mut Expr, parts: &mut Vec<Stmt>) {
        let args = match call {
            Expr::Await(inner) => return self.prepare(inner, parts),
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
            self.prepared(arg, parts);
        }
    }

    /// A prepared argument, including any guard that a temporary borrow keeps alive.
    fn prepared(&mut self, arg: &mut Expr, parts: &mut Vec<Stmt>) {
        let name = self.names.fresh("input");
        let value = Some(std::mem::replace(arg, Expr::Name(name.clone())));
        parts.push(self.at_hand(StmtKind::Let { name, mutable: false, ty: None, value }));
    }
}
