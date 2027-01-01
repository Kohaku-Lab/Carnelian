//! Backslash escapes in text, bytes and interpolated fragments.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::lexer::texts::unicode;

impl Lexer<'_> {
    /// An escape beginning at the next backslash, or a line joined to the next one.
    pub(in crate::syntax::lexer) fn escaped(&mut self, bytes: bool) -> Option<char> {
        let start = self.at;
        self.at += 1;
        let one = self.next()?;
        self.at += one.len_utf8();
        Some(match one {
            '\n' => return None,
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'v' => '\x0b',
            '\\' | '\'' | '"' => one,

            '0'..='7' => return self.octal(start),
            'x' => return self.coded(start, 2),
            'u' if !bytes => return self.coded(start, 4),
            'U' if !bytes => return self.coded(start, 8),
            'N' if !bytes => return self.named(start),
            _ => {
                self.wrong(start, format!("`\\{one}` means nothing here; use a raw literal or write `\\\\` for a backslash"));
                return None;
            }
        })
    }

    /// Up to three octal digits for one byte or character.
    fn octal(&mut self, start: usize) -> Option<char> {
        while self.at < start + 4 && matches!(self.next(), Some('0'..='7')) {
            self.at += 1;
        }

        match u8::from_str_radix(&self.text[start + 1..self.at], 8) {
            Ok(n) => Some(char::from(n)),
            Err(_) => {
                self.wrong(
                    start,
                    "an octal escape goes up to `\\377`; use a raw literal for a literal backslash",
                );
                None
            }
        }
    }

    /// Exactly two, four or eight hexadecimal digits for a Unicode scalar.
    fn coded(&mut self, start: usize, count: usize) -> Option<char> {
        let digits = self.rest().get(..count).filter(|s| s.bytes().all(|c| c.is_ascii_hexdigit()));
        let Some(digits) = digits else {
            self.wrong(
                start,
                format!("write exactly {count} hexadecimal digits after this escape"),
            );
            return None;
        };

        let code = u32::from_str_radix(digits, 16).ok().and_then(char::from_u32);
        self.at += count;
        if code.is_none() {
            self.wrong(start, "write a Unicode character up to U+10FFFF, outside U+D800 to U+DFFF");
        }
        code
    }

    /// A character name between braces, including Unicode aliases.
    fn named(&mut self, start: usize) -> Option<char> {
        let spelling = "write a Unicode name between braces, as in `\\N{SNOWMAN}`";
        if self.next() != Some('{') {
            self.wrong(start, spelling);
            return None;
        }
        self.at += 1;
        let name = self.take_while(|c| !matches!(c, '}' | '\n' | '\'' | '"' | '\\'));
        if self.next() != Some('}') || name.is_empty() {
            self.wrong(start, spelling);
            return None;
        }
        self.at += 1;

        let found = unicode::character(&name);
        if found.is_none() {
            let hint = unicode::suggestion(&name).map_or_else(
                || "use `\\u` with four hex digits or `\\U` with eight".to_owned(),
                |near| format!("did you mean `\\N{{{near}}}`?"),
            );
            self.wrong(start, format!("there is no Unicode character named `{name}`; {hint}"));
        }
        found
    }
}
