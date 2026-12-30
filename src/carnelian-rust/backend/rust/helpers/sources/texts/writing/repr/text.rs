//! Strings as written in a program.

impl Repr for String {
    fn write(&self, out: &mut String) {
        self.as_str().write(out);
    }
}

impl Repr for str {
    fn write(&self, out: &mut String) {
        let quote = if self.contains('\'') && !self.contains('"') { '"' } else { '\'' };

        out.push(quote);
        for one in self.chars() {
            match one {
                '\n' => *out += "\\n",
                '\r' => *out += "\\r",
                '\t' => *out += "\\t",
                '\\' => *out += "\\\\",
                _ if one == quote => out.extend(['\\', one]),
                _ if is_printable(one) => out.push(one),

                '\0'..='\u{ff}' => *out += &format!("\\x{:02x}", one as u32),
                '\0'..='\u{ffff}' => *out += &format!("\\u{:04x}", one as u32),
                _ => *out += &format!("\\U{:08x}", one as u32),
            }
        }
        out.push(quote);
    }
}

/// Whether a character is written as it is: all but controls, marks of format, private ones and
/// spaces other than the one between words.
fn is_printable(one: char) -> bool {
    !matches!(one,
        '\0'..='\u{1f}' | '\u{7f}'..='\u{a0}' | '\u{ad}' | '\u{600}'..='\u{605}' | '\u{61c}'
        | '\u{6dd}' | '\u{70f}' | '\u{890}'..='\u{891}' | '\u{8e2}' | '\u{1680}' | '\u{180e}'
        | '\u{2000}'..='\u{200f}' | '\u{2028}'..='\u{202f}' | '\u{205f}'..='\u{2064}'
        | '\u{2066}'..='\u{206f}' | '\u{3000}' | '\u{e000}'..='\u{f8ff}' | '\u{feff}'
        | '\u{fff9}'..='\u{fffb}' | '\u{110bd}' | '\u{110cd}' | '\u{13430}'..='\u{1343f}'
        | '\u{1bca0}'..='\u{1bca3}' | '\u{1d173}'..='\u{1d17a}' | '\u{e0001}'
        | '\u{e0020}'..='\u{e007f}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}')
}
