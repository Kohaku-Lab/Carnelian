//! Lines of a text.

/// The lines of a text, split at every Unicode line boundary.
pub fn splitlines(text: &str, keep_ends: bool) -> Vec<String> {
    let mut lines = Vec::new();
    let mut start = 0;
    let mut chars = text.char_indices().peekable();

    while let Some((at, one)) = chars.next() {
        let is_break = matches!(
            one,
            '\n' | '\r' | '\x0b' | '\x0c' | '\x1c'..='\x1e' | '\u{0085}' | '\u{2028}' | '\u{2029}'
        );
        if !is_break {
            continue;
        }

        let mut end = at + one.len_utf8();
        if one == '\r' && chars.peek().is_some_and(|(_, next)| *next == '\n') {
            chars.next();
            end += 1;
        }
        lines.push(text[start..if keep_ends { end } else { at }].to_owned());
        start = end;
    }

    if start < text.len() {
        lines.push(text[start..].to_owned());
    }
    lines
}
