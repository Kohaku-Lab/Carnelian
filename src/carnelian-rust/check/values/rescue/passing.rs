//! The source expression and repair for passing the unhandled errors of a call on.

use super::going_on::{awaited_call, behind, is_word, stands_alone, suggestion};
use crate::check::checker::Checker;
use crate::diagnostics::Edit;
use crate::program::Expr;
use crate::source::Span;
use crate::syntax::{lex, Token as Piece};

/// The tokens beside a call, its full span and the text of the possibly awaited expression.
pub(super) fn site<'a>(
    tokens: &'a [Piece],
    call: &Expr,
    written: &str,
) -> (&'a [Piece], &'a [Piece], Span, String, bool) {
    let before = &tokens[..tokens.partition_point(|one| one.span.end <= call.span.start)];
    let after = &tokens[tokens.partition_point(|one| one.span.start < call.span.end)..];
    let (before, span, text) = match before.split_last() {
        Some((wait, rest)) if is_word(wait, "await") && awaited_call(call) => {
            (rest, Span::new(wait.span.start, call.span.end), format!("await {written}"))
        }
        _ => (before, call.span, written.to_owned()),
    };

    let alone = stands_alone(before, after.first().map(|one| &one.kind));
    (before, after, span, text, alone)
}

impl Checker {
    /// Offers an explicit `or raise` when only some alternatives are caught.
    pub(super) fn suggest_pass(&mut self, call: &Expr, written: &str) {
        let Some(wrong) = self.found.pop() else { return };
        let (tokens, _) = lex(&self.own_source.text);
        let (before, after, span, text, alone) = site(&tokens, call, written);
        let hint = suggestion(before, after, &text, "or raise");
        let edit = Edit { changes: behind(span, "or raise", alone), keeps: true };
        self.found.push(wrong.or("pass the other on", hint).edit(edit));
    }
}
