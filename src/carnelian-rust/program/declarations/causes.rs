//! What the errors of a module are made of, and which of them stay on one thread.

use std::collections::{BTreeMap, BTreeSet};

/// The error type of a function and the variant for each error it can raise.
#[derive(Clone, Debug)]
pub struct Raised {
    pub ty: String,
    pub cases: Vec<(String, String)>,
}

/// A function's escaping payloads and the definitions that attach a typed cause.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Escapes {
    pub payloads: BTreeSet<String>,
    pub typed: BTreeSet<String>,
    /// The calls whose error alternatives can grow when another implementation is in scope.
    pub calls: BTreeSet<String>,
    pub problem: Option<String>,
}

impl Escapes {
    /// The alternatives known to either of two callers of the same method.
    fn include(&mut self, other: Self) {
        self.payloads.extend(other.payloads);
        self.typed.extend(other.typed);
        self.calls.extend(other.calls);
        if self.problem.is_none() {
            self.problem = other.problem;
        }
    }

    /// The same alternatives in the caller's namespace.
    fn moved(&self, name: &impl Fn(&str) -> String) -> Self {
        Self {
            payloads: self.payloads.iter().map(|s| name(s)).collect(),
            typed: self.typed.iter().map(|s| name(s)).collect(),
            calls: self.calls.iter().map(|s| name(s)).collect(),
            problem: self.problem.clone(),
        }
    }
}

/// The possible causes of each error and a witness for each thread-local error.
#[derive(Clone, Debug, Default)]
pub struct Causes {
    pub local: BTreeMap<String, String>,
    pub edges: BTreeMap<String, BTreeSet<String>>,
    pub portable: BTreeSet<String>,
    /// The errors that get another one as their cause somewhere.
    pub caused: BTreeSet<String>,
    /// The errors whose existing cause may be explicitly cleared.
    pub cleared: BTreeSet<String>,
    /// Earlier failures that an IO error may have to carry across threads.
    pub before_io: BTreeSet<String>,
    /// Error summaries shared with callers, including callers in another file.
    pub escapes: BTreeMap<String, Escapes>,
    /// Cause assignments by defining function in this file only.
    pub assignments: BTreeMap<String, BTreeSet<usize>>,
    pub needed: BTreeSet<String>,
    /// Concrete payloads known at the boundary of each synchronous worker.
    pub delivery: BTreeMap<String, BTreeSet<String>>,
    /// Cause assignments whose payloads are required at a worker boundary.
    pub concrete: BTreeSet<usize>,
    /// The first unprovable escape and what it could leave behind.
    pub refused: BTreeMap<String, crate::source::Span>,
}

/// Which files of a project know the exception of an error, for a file that meets one of another file.
#[derive(Clone, Debug, Default)]
pub struct KnownErrors {
    /// The bindings of the others, from inside of that of this file.
    pub others: Vec<String>,
    /// Whether this file is one that others ask.
    pub is_asked: bool,
}

impl Causes {
    /// An importer sees the defining location, never a byte offset into a different file.
    pub fn offered(&self, file: &crate::source::SourceFile) -> Self {
        let mut copy = self.clone();
        for (name, span) in std::mem::take(&mut copy.refused) {
            if let Some(why) = copy.escapes.get_mut(&name).and_then(|e| e.problem.as_mut()) {
                *why += &format!(" ({}:{})", file.name, file.place(span.start).line);
            }
        }
        copy
    }

    /// Includes the causes of another module under the names used in this one.
    pub fn include(&mut self, other: &Self, name: impl Fn(&str) -> String) {
        for (error, reason) in &other.local {
            self.local.entry(name(error)).or_insert_with(|| reason.clone());
        }
        for (error, causes) in &other.edges {
            let known = self.edges.entry(name(error)).or_default();
            known.extend(causes.iter().map(|cause| name(cause)));
        }

        for (function, errors) in &other.escapes {
            self.escapes.entry(name(function)).or_default().include(errors.moved(&name));
        }
        self.needed.extend(other.needed.iter().map(|s| name(s)));
        self.portable.extend(other.portable.iter().map(|error| name(error)));
        self.before_io.extend(other.before_io.iter().map(|error| name(error)));
    }

    /// Whether a portable failure must retain an earlier error by name and message.
    pub fn records(&self) -> bool {
        let portable = |one: &String| {
            !self.local.contains_key(one)
                && (self.edges.contains_key(one) || self.portable.contains(one))
        };
        let others =
            self.edges.iter().filter(|(error, _)| portable(error)).flat_map(|(_, causes)| causes);
        self.before_io.iter().chain(others).any(|one| !portable(one))
    }

    /// Follows the cause chain until every error that may hold a local value is known.
    pub fn settle(&mut self) {
        loop {
            let before = self.local.len();
            for (name, causes) in &self.edges {
                if self.local.contains_key(name) {
                    continue;
                }
                if let Some(path) = causes.iter().find_map(|one| self.local.get(one)) {
                    self.local.insert(name.clone(), format!("{name}.cause -> {path}"));
                }
            }

            if before == self.local.len() {
                break;
            }
        }
    }
}
