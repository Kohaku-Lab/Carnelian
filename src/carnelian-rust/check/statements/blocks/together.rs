//! Independent calls whose results become available together.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::check::flow::{given_by, mentions};
use crate::check::values::given_in;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::StmtKind;
use crate::source::Span;
use crate::syntax::tree::{self, ExprKind, StmtKind as Line};

/// Whether a line is one call, and if so whether it waits for it.
fn call(line: &tree::Stmt) -> Option<bool> {
    let value = match &line.kind {
        Line::Assign { value, .. } | Line::Value(value) => value,
        Line::Unpack { target, rest: None, value } => {
            if !target.leaves().iter().all(|part| matches!(part.kind, ExprKind::Name(_))) {
                return None;
            }
            value
        }
        _ => return None,
    };

    let value = match &value.kind {
        ExprKind::Rescue { value, .. } => &**value,
        _ => value,
    };
    match &value.kind {
        ExprKind::Await(inner) if matches!(inner.kind, ExprKind::Call { .. }) => Some(true),
        ExprKind::Call { .. } => Some(false),
        _ => None,
    }
}

/// A comprehension in a block needs a function to run as the job.
fn not_call(line: &tree::Stmt) -> Diagnostic {
    let message = "`together` takes assignments and calls; put this in a function and call it here";
    let why = Diagnostic::new(Kind::Syntax, line.span, message);
    let (Line::Assign { value, .. } | Line::Value(value)) = &line.kind else { return why };
    let kind = match &value.kind {
        ExprKind::Rescue { value, .. } => &value.kind,
        kind => kind,
    };

    match kind {
        ExprKind::Comprehension(_)
        | ExprKind::DictComprehension(_)
        | ExprKind::SetComprehension(_) => {
            let given = given_by(line, &|_| false);
            let target = given.into_iter().next().map_or("result", |(name, _)| name);

            why.or(
                "return the comprehension from a function",
                format!("{target} = make_items(...)"),
            )
        }
        _ => why,
    }
}

impl Checker {
    /// The checked lines of a `together` block.
    pub fn together(&mut self, lines: &[tree::Stmt], span: Span) -> StmtKind {
        if !self.independent_names(lines) {
            return StmtKind::Pass;
        }

        let before = self.found.len();
        let body = self.block(lines);
        if self.found.len() != before {
            return StmtKind::Pass;
        }

        let mut uses = Vec::new();
        for line in &body {
            let mut access = Vec::new();
            for value in line.values() {
                let changed = value.changed_vars();
                for var in value.vars() {
                    access.push((var, changed.contains(&var), line.span));
                }
            }

            for &(var, writes, _) in &access {
                for &(other, changed, earlier) in &uses {
                    if (writes || changed) && var == other {
                        self.concurrent_change(var, earlier, line.span);
                        return StmtKind::Pass;
                    }
                }
            }
            uses.extend(access);
        }

        self.group_cleanup(&body, span);
        StmtKind::Together(body)
    }

    /// A value that one concurrent line changes while another uses it.
    fn concurrent_change(&mut self, var: usize, earlier: Span, line: Span) {
        let name = &self.vars[var].name;
        let first = self.own_source.place(earlier.start).line;
        let second = self.own_source.place(line.start).line;
        let message = format!(
            "lines {first} and {second} both use `{name}`, and one changes it; run them in order"
        );
        self.wrong(Kind::Type, line, message);
    }

    /// Whether the lines bind fresh names and never depend on each other.
    fn independent_names(&mut self, lines: &[tree::Stmt]) -> bool {
        let mut names = BTreeSet::new();
        let mut waiting = None;
        for line in lines {
            let Some(waits) = call(line) else {
                self.found.push(not_call(line));
                return false;
            };

            if waiting.replace(waits).is_some_and(|first| first != waits) {
                let message = "some lines of `together` wait and others do not";
                self.wrong(Kind::Type, line.span, format!("{message}; use two `together` blocks"));
                return false;
            }

            let bound = || given_in(std::slice::from_ref(line));

            for (word, name) in given_by(line, &|one| self.exits_behind(one, bound)) {
                if self.discarded_name(word) {
                    continue;
                }
                if self.meaning(word).is_some() || !names.insert(word) {
                    let text =
                        format!("`{word}` already has a value; use a new name in `together`");
                    self.wrong(Kind::Name, name.span, text);
                    return false;
                }
            }
        }

        for read in mentions(lines) {
            if names.contains(read.name.as_str()) {
                let span = Span::new(read.at, read.at + read.name.len());
                let text = format!(
                    "these lines start together; `{}` is not available until the block ends",
                    read.name
                );
                self.wrong(Kind::Name, span, text);
                return false;
            }
        }
        true
    }
}
