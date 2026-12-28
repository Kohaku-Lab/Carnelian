//! Texts that say what something is for.

use crate::backend::rust::text::Rust;
use crate::source::Span;

/// Writes a text as comments that begin with `mark`, `///` or `//!`.
pub fn doc(out: &mut Rust, deep: usize, mark: &str, text: &Option<String>, origin: Option<Span>) {
    for line in text.iter().flat_map(|text| lines(text)) {
        out.line(deep, format!("{mark} {line}").trim_end(), origin);
    }
}

/// The lines of a text for rustdoc. That takes lines that stand deep for Rust, and runs them as a
/// test; so they get a fence that says what they are.
fn lines(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut is_deep = false;
    let mut is_fenced = false;

    for line in text.lines().map(str::trim_end) {
        let was_blank = out.last().is_none_or(|last| last.is_empty());

        // The end of deep lines, before the space behind them.
        if is_deep && !line.is_empty() && !line.starts_with("    ") {
            let blank = out.iter().rev().take_while(|last| last.is_empty()).count();
            out.insert(out.len() - blank, "```".to_owned());
            is_deep = false;
        }

        // A fence of the user stays, and says what is in it.
        if !is_deep && line.trim_start().starts_with("```") {
            let is_bare = !is_fenced && line.trim_start() == "```";
            is_fenced = !is_fenced;
            out.push(if is_bare { format!("{line}text") } else { line.to_owned() });
            continue;
        }

        if !is_deep && !is_fenced && was_blank && line.starts_with("    ") {
            out.push("```text".to_owned());
            is_deep = true;
        }
        out.push(line.to_owned());
    }

    if is_deep {
        out.push("```".to_owned());
    }
    out
}
