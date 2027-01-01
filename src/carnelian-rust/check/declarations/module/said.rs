//! What was found, as it is said to the reader.

use crate::check::declarations::shaped::ABOVE;
use crate::check::near::{without_near_paths, BUILTIN};
use crate::diagnostics::{Diagnostic, Edit};
use crate::program::CopiedSpan;

/// Puts mistakes in their order. The lines of a class above stand in the ones below it, too, where its names
/// begin with `above.`: these are said as they were written, and once.
pub fn plainly(found: &mut Vec<Diagnostic>, copied: &[CopiedSpan], own_name: &str) {
    for one in found.iter_mut() {
        for repair in &mut one.repairs {
            repair.edit = repair.edit.take().and_then(|edit| here(edit, copied, own_name));
        }

        if let Some(entry) = copied.iter().find(|entry| entry.resolve(one.span).is_some()) {
            if let Some((source, orig)) = entry.resolve(one.span) {
                if source.name == own_name {
                    one.span = orig;
                } else {
                    let line = source.place(orig.start).line;
                    one.span = entry.class_span();
                    one.message = format!("{} (from {}:{line})", one.message, source.name);
                }
            }
        }

        let repairs = one.repairs.iter_mut().flat_map(|one| [&mut one.means, &mut one.write]);
        for text in repairs.chain([&mut one.message]) {
            *text = without_near_paths(&without_above(text).replace(BUILTIN, ""));
        }
    }
    found.sort_by_key(|one| one.span.start);
    found.dedup_by(|one, first| one.span == first.span && one.message == first.message);
}

/// An edit at the places where its lines were written, or none if that is another file.
fn here(mut edit: Edit, copied: &[CopiedSpan], own_name: &str) -> Option<Edit> {
    for (span, _) in &mut edit.changes {
        if let Some((source, original)) = copied.iter().find_map(|entry| entry.resolve(*span)) {
            if source.name != own_name {
                return None;
            }
            *span = original;
        }
    }
    Some(edit)
}

/// Removes `above.` and `above.0.` prefixes from a diagnostic text.
fn without_above(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(ABOVE) {
        out.push_str(&rest[..at]);
        rest = &rest[at + ABOVE.len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 && rest.as_bytes().get(digits) == Some(&b'.') {
            rest = &rest[digits + 1..];
        }
    }
    out.push_str(rest);
    out
}
