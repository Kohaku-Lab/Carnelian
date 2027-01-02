//! Refusals reported at the original Python line, without Carnelian repair suggestions.

use crate::diagnostics::{Diagnostic, Kind};
use crate::source::{SourceFile, Span};

pub(super) type Checked<T = ()> = Result<T, (Span, &'static str)>;
pub(super) const SHARED: &str =
    "the result could share mutable storage with an argument or module constant";

/// Prefer an explanation from the operation itself to a secondary type mismatch.
pub(in crate::cargo::running) fn diagnostic(file: &SourceFile, errors: Vec<Diagnostic>) -> String {
    let why = errors.iter().find(|why| why.python.is_some()).unwrap_or(&errors[0]);
    let reason = why.python.unwrap_or(match why.kind {
        Kind::Type => "the compiler could not verify the types here",
        Kind::Name => "this name is not available in the compiled function",
        Kind::Syntax => "this syntax is not supported in a compiled function",
        _ => "this operation needs Python",
    });
    format!("{}: {reason}", file.place(why.span.start).line)
}

/// Only the embedded math library is available. Check before resolving any import.
pub(in crate::cargo::running) fn closed(file: &SourceFile) -> Result<(), String> {
    let (tokens, _) = crate::syntax::lex(&file.text);
    if tokens.iter().any(|token| matches!(token.kind, crate::syntax::Kind::Rust(_))) {
        return Err("a Python specialization cannot contain inline Rust".into());
    }

    let (tree, _) = crate::syntax::parse(file);
    if tree.imports.iter().any(|one| {
        one.origin != crate::syntax::tree::Origin::Std
            || !matches!(one.path.as_slice(), [name] if name.text == "math")
    }) {
        return Err("a Python specialization cannot import other files".into());
    }
    Ok(())
}
