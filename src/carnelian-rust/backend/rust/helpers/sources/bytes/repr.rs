//! Bytes as written in a program (`b'...'`).

/// A byte slice formatted in Python's `b'...'` notation.
#[derive(PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Bytes<'a>(pub &'a [u8]);

impl Repr for Bytes<'_> {
    fn write(&self, out: &mut String) {
        let quote = if self.0.contains(&b'\'') && !self.0.contains(&b'"') { '"' } else { '\'' };
        out.push('b');
        out.push(quote);

        for &one in self.0 {
            match one {
                b'\t' => *out += "\\t",
                b'\n' => *out += "\\n",
                b'\r' => *out += "\\r",
                b'\\' => *out += "\\\\",
                _ if one == quote as u8 => out.extend(['\\', quote]),
                0x20..=0x7e => out.push(one as char),
                _ => *out += &format!("\\x{one:02x}"),
            }
        }
        out.push(quote);
    }
}
