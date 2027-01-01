//! What to write where a call may fail and nothing says what happens then.

use crate::check::checker::Checker;
use crate::check::values::rescue::{list, said};
use crate::diagnostics::{Diagnostic, Edit, Kind};
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::ERRORS;

/// What is written at each place.
type Changes = Vec<(Span, String)>;

impl Checker {
    /// Says that nothing is said about a call that may fail.
    pub(super) fn not_handled(&mut self, call: &Expr, raises: &[String], written: &str) {
        let message =
            format!("this may raise {}, and nothing says what happens then", list(raises));

        // Before the `as` of a `with` it stands in brackets.
        let is_held = call.span == self.with_value;
        let write = |how: &str| match is_held {
            true => format!("({written} or {how})"),
            false => format!("{written} or {how}"),
        };

        // The first line has to say what goes on.
        let is_said = |error: &&String| self.raises.iter().any(|one| self.covers(one, error));
        let missing: Vec<String> = raises.iter().filter(|error| !is_said(error)).cloned().collect();
        let goes_on = self.also_raises(&missing).map(|mut changes| {
            changes.extend(self.with_or(call.span, "raise"));
            Edit { changes, keeps: true }
        });
        let stops = Edit { changes: self.with_or(call.span, "stop"), keeps: false };

        let wrong = Diagnostic::new(Kind::Error, call.span, message)
            .or("pass it on to the caller", write("raise"))
            .edit(goes_on)
            .or("raise an error of your own", write("raise SomeError(...)"))
            .or("end the program there", write("stop"))
            .edit(stops);
        self.found.push(wrong);
    }

    /// The changes after which the function at hand may raise these errors, too. `None` where its first line cannot say
    /// that, or has no name for one of them.
    pub(super) fn also_raises(&self, errors: &[String]) -> Option<Changes> {
        if errors.is_empty() {
            return Some(Vec::new());
        }

        // One that stands there and is a kind of a new one would have to go.
        let (end, has_some) = self.first_line?;
        let covers = |error: &String| self.raises.iter().any(|one| self.covers(error, one));
        let has_name = |error: &String| {
            let name = said(error);
            ERRORS.contains(&name) || self.full(name) == *error && self.errors.contains(error)
        };
        if !errors.iter().all(|error| has_name(error) && !covers(error)) {
            return None;
        }

        let names: Vec<&str> = errors.iter().map(|error| said(error)).collect();
        let before = if has_some { ", " } else { " raise " };
        Some(vec![(end, format!("{before}{}", names.join(", ")))])
    }

    /// `or raise` behind a call, with brackets around both where other words stand beside them.
    fn with_or(&self, span: Span, how: &str) -> Changes {
        let behind = Span::new(span.end, span.end);
        if stands_alone(&self.own_source.text, span) {
            return vec![(behind, format!(" or {how}"))];
        }
        let before = Span::new(span.start, span.start);
        vec![(before, "(".to_owned()), (behind, format!(" or {how})"))]
    }
}

/// Whether nothing beside a value would be taken together with the `or` behind it.
fn stands_alone(text: &str, span: Span) -> bool {
    let (Some(before), Some(after)) = (text.get(..span.start), text.get(span.end..)) else {
        return false;
    };
    let line = before.rsplit('\n').next().unwrap_or(before).trim();
    let after = after.trim_start_matches(' ');

    let is_end = after.is_empty() || after.starts_with(['\n', '\r', ')', ',', ']', '}', ':', '#']);
    let is_walk = line.starts_with("for ") && line.ends_with(" in") && after.starts_with(':');
    let is_given =
        line.ends_with('=') && !["==", "!=", "<=", ">="].iter().any(|one| line.ends_with(one));
    let is_first = line.is_empty() || line.ends_with(['(', ',', '[', '{', ':']) || line == "return";
    is_end && (is_walk || is_given || is_first)
}

/// The end of the first line of a function, and whether errors stand there, if somebody can write more of them there.
pub fn may_raise_more(function: &tree::Function, is_test: bool) -> Option<(Span, bool)> {
    let is_free = function.contract.is_none() && !function.is_copy && !function.is_added;
    let is_special = function.name.text.starts_with("__") && function.name.text != "__init__";
    (is_free && !is_special && !is_test).then_some((function.end, !function.raises.is_empty()))
}
