//! A diagnostic as text for a terminal.

use crate::diagnostics::{Diagnostic, Repair};
use crate::source::SourceFile;

/// The position, what is wrong, the line with the place marked, and the repairs.
pub fn render(diagnostic: &Diagnostic, file: &SourceFile) -> String {
    let file = diagnostic.origin.as_deref().unwrap_or(file);
    let place = file.place(diagnostic.span.start);
    let number = place.line.to_string();
    let margin = " ".repeat(number.len());

    // The headline.
    let mut out = format!(
        "{}:{}:{}: {}: {}\n",
        file.name,
        place.line,
        place.column,
        diagnostic.kind.word(),
        diagnostic.message,
    );

    // The line, and the marks below it.
    let line = file.line(place.line);
    out += &format!("{margin} |\n{number} | {line}\n{margin} | {}\n", marks(diagnostic, file));

    // The repairs, with what to write in one column.
    let longest = diagnostic.repairs.iter().map(|one| width(&one.means)).max().unwrap_or(0);
    for Repair { means, write, .. } in &diagnostic.repairs {
        let gap = " ".repeat(longest - width(means));
        out += &format!("{margin} = {means}: {gap}{write}\n");
    }

    out
}

/// The spaces and `^` that stand below the marked part of the first line.
fn marks(diagnostic: &Diagnostic, file: &SourceFile) -> String {
    let first = file.place(diagnostic.span.start);
    let last = file.place(diagnostic.span.end);
    let line = file.line(first.line);

    let before: String = line.chars().take(first.column - 1).collect();
    let count = if last.line == first.line { last.column - first.column } else { usize::MAX };
    let marked: String = line.chars().skip(first.column - 1).take(count).collect();

    " ".repeat(width(&before)) + &"^".repeat(width(&marked).max(1))
}

/// The columns a terminal gives to `text`.
fn width(text: &str) -> usize {
    text.chars().map(|one| if is_wide(one) { 2 } else { 1 }).sum()
}

/// Whether a character takes two columns, as Chinese, Japanese, Korean and pictures do.
fn is_wide(one: char) -> bool {
    matches!(
        one as u32,
        0x1100..=0x115f
            | 0x2e80..=0xa4cf
            | 0xac00..=0xd7a3
            | 0xf900..=0xfaff
            | 0xfe30..=0xfe6f
            | 0xff00..=0xff60
            | 0xffe0..=0xffe6
            | 0x1f300..=0x1faff
            | 0x20000..=0x3fffd
    )
}
