//! Places in a file, as the protocol counts them: lines from 0, and columns in units of UTF-16.

use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::Json;
use crate::serve::messages::{object, text};
use crate::source::{SourceFile, Span};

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

/// The byte offset of a UTF-16 cursor, excluding the middle of a surrogate pair.
pub fn offset(file: &SourceFile, point: &Json) -> Option<usize> {
    let line = point.get("line").number();
    let column = point.get("character").number();
    let mut at = 0;
    let mut lines = file.text.split('\n');
    for _ in 0..line {
        at += lines.next()?.len() + 1;
    }

    let mut units = 0;
    for c in lines.next()?.chars() {
        if units >= column {
            break;
        }
        units += c.len_utf16();
        at += c.len_utf8();
    }
    (units == column).then_some(at)
}

/// A source span in protocol coordinates.
pub fn range(file: &SourceFile, span: Span) -> Json {
    object([
        ("start", position(file, span.start)),
        ("end", position(file, span.end.max(span.start))),
    ])
}

/// Project widths are information, not an error or a warning.
pub fn numeric_note(file: &SourceFile, settings: &str) -> Json {
    object([
        ("range", range(file, Span::new(0, 0))),
        ("severity", Json::Number(3.0)),
        ("code", text("numbers")),
        ("source", text("carnelian")),
        ("message", text(settings)),
    ])
}

/// A mistake with its repairs, for the list of an editor.
pub fn shown(file: &SourceFile, one: &Diagnostic) -> Json {
    let (at, message) = if let Some(origin) = &one.origin {
        let place = origin.place(one.span.start);
        let where_ = format!("{}:{}:{}", origin.name, place.line, place.column);
        (Span::new(0, 0), format!("{where_}: {}", one.message))
    } else {
        (one.span, one.message.clone())
    };
    let range = range(file, at);
    let severity = if one.kind == Kind::Warning { 2.0 } else { 1.0 };

    let repairs = one.repairs.iter().map(|one| format!("\n{}: {}", one.means, one.write));
    let message = message + &repairs.collect::<String>();
    object([
        ("range", range),
        ("severity", Json::Number(severity)),
        ("code", text(one.kind.word())),
        ("source", text("carnelian")),
        ("message", text(message)),
    ])
}
