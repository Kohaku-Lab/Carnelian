//! Places in a file, as the protocol counts them: lines from 0, and columns in units of UTF-16.

use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::source::SourceFile;

/// The place of an offset.
fn position(file: &SourceFile, offset: usize) -> Json {
    let place = file.place(offset);
    let before = file.line(place.line).chars().take(place.column - 1);
    let column: usize = before.map(char::len_utf16).sum();

    object([
        ("line", Json::Number((place.line - 1) as f64)),
        ("character", Json::Number(column as f64)),
    ])
}

/// A mistake with its repairs, for the list of an editor.
pub fn shown(file: &SourceFile, one: &Diagnostic) -> Json {
    let range = object([
        ("start", position(file, one.span.start)),
        ("end", position(file, one.span.end.max(one.span.start))),
    ]);
    let severity = if one.kind == Kind::Warning { 2.0 } else { 1.0 };

    let repairs = one.repairs.iter().map(|one| format!("\n{}: {}", one.means, one.write));
    let message = one.message.clone() + &repairs.collect::<String>();
    object([
        ("range", range),
        ("severity", Json::Number(severity)),
        ("code", text(one.kind.word())),
        ("source", text("carnelian")),
        ("message", text(message)),
    ])
}
