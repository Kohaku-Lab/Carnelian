//! The tokens within a line.

use crate::syntax::lexer::scan::{is_space, Lexer};
use crate::syntax::token::{is_keyword, Kind, MARKS};

impl Lexer<'_> {
    /// Reads the next piece of a line. False when the line is over.
    pub fn piece(&mut self) -> bool {
        self.take_while(is_space);
        self.comment();

        match self.next() {
            None | Some('\n') => return self.line_end(),
            Some('"' | '\'') => self.quoted(self.at, ""),
            Some(one) if one.is_alphabetic() || one == '_' => self.word(),
            Some('.') if self.rest()[1..].starts_with(|c: char| c.is_ascii_digit()) => {
                self.number()
            }
            Some(one) if one.is_ascii_digit() => self.number(),
            Some(one) => self.mark(one),
        }
        true
    }

    /// Ends the line, unless a bracket is still open. True when the line goes on.
    fn line_end(&mut self) -> bool {
        let goes_on = self.open > 0 && self.next().is_some() && !self.is_before_declaration();
        if !goes_on {
            self.open = 0;
            self.push(Kind::Newline, self.at);
        }

        self.skip_line_end();
        goes_on
    }

    /// Whether the line after this line end begins a declaration at the left edge.
    fn is_before_declaration(&self) -> bool {
        self.rest().starts_with(
            "
def ",
        )
    }

    /// Reads a name, keyword or string prefix.
    fn word(&mut self) {
        let start = self.at;
        let word = self.take_while(|one| one.is_alphanumeric() || one == '_');
        if word.len() <= 2 && self.rest().starts_with(['"', '\'']) {
            let prefix = word.to_ascii_lowercase();
            match prefix.as_str() {
                "u" | "r" | "b" | "f" | "t" | "br" | "rb" | "fr" | "rf" | "tr" | "rt" => {
                    return self.quoted(start, &prefix);
                }
                _ => {}
            }
        }
        self.push(Kind::Word(word), start);
    }

    /// A decimal integer or a float, with an optional exponent.
    fn number(&mut self) {
        let start = self.at;
        if self.based_number() {
            return;
        }
        self.digits();
        let point = self.rest().strip_prefix('.').is_some_and(decimal_point);
        if point {
            self.at += 1;
            self.digits();
        }

        let exponent = self.rest().starts_with(['e', 'E']);
        if exponent {
            self.at += 1;
            self.at += usize::from(self.rest().starts_with(['+', '-']));
            if !self.next().is_some_and(|c| c.is_ascii_digit() || c == '_') {
                self.wrong(start, "the exponent needs digits; write `1e3` or `1e-3`");
            }
            self.digits();
        }

        let written = self.text[start..self.at].replace('_', "");
        let kind = if point || exponent {
            Kind::Float(decimal(written))
        } else {
            let plain = written.trim_start_matches('0');
            if !plain.is_empty() && written.starts_with('0') {
                self.wrong(start, format!("a decimal integer cannot start with zero; write `{plain}` or use `0o` for octal"));
            }
            Kind::Int(written)
        };

        if self.rest().starts_with(['j', 'J']) {
            self.at += 1;
            self.wrong(start, "complex numbers are not supported yet");
        }
        self.push(kind, start);
    }

    /// Reads a number such as `0xff`, `0b101` or `0o17`, if one stands here.
    fn based_number(&mut self) -> bool {
        let base = match self.rest().get(..2) {
            Some("0x" | "0X") => 16,
            Some("0b" | "0B") => 2,
            Some("0o" | "0O") => 8,
            _ => return false,
        };

        let start = self.at;
        self.at += 2;
        let digits = self.take_while(|one| one.is_ascii_alphanumeric() || one == '_');
        let part = digits.strip_prefix('_').unwrap_or(&digits);

        if part.is_empty() || !part.chars().all(|one| one.is_digit(base) || one == '_') {
            self.wrong(
                start,
                format!(
                    "write digits in base {base} after the prefix, as in `0x1f`, `0o17` or `0b10`"
                ),
            );
        } else {
            self.separators(start, part);
        }

        let written = self.text[start..start + 2].to_lowercase() + &digits.replace('_', "");
        self.push(Kind::Int(written), start);
        true
    }

    /// Steps over a decimal digit part.
    fn digits(&mut self) {
        let start = self.at;
        let digits = self.take_while(|one| one.is_ascii_digit() || one == '_');
        self.separators(start, &digits);
    }

    /// A single underscore separates two digits of the same part.
    fn separators(&mut self, start: usize, digits: &str) {
        if digits.starts_with('_') || digits.ends_with('_') || digits.contains("__") {
            self.wrong(start, "put one `_` between digits, as in `1_000`, or leave it out");
        }
    }

    /// Reads an operator or a bracket, which begins with `first`.
    fn mark(&mut self, first: char) {
        let start = self.at;
        if self.rest().starts_with("\\\n") {
            self.at += 1;
            return self.wrong(start, "to continue on another line, put parentheses around the expression instead of using `\\`");
        }

        let Some(mark) = MARKS.iter().find(|mark| self.rest().starts_with(**mark)) else {
            self.at += first.len_utf8();
            return self.wrong(start, format!("`{first}` means nothing here"));
        };

        match *mark {
            "(" | "[" | "{" => self.open += 1,
            ")" | "]" | "}" => self.open = self.open.saturating_sub(1),
            _ => {}
        }

        self.at += mark.len();
        self.push(Kind::Mark(mark), start);
    }
}

/// A dot before a method name belongs to the call, as in `2.is_even()`.
fn decimal_point(after: &str) -> bool {
    let next = after.trim_start_matches([' ', '\t']);
    let Some(first) = next.chars().next() else { return true };
    if !first.is_alphabetic() && first != '_' {
        return true;
    }
    let end = next.find(|c: char| !c.is_alphanumeric() && c != '_').unwrap_or(next.len());
    let word = &next[..end];
    if after.len() != next.len() {
        return is_keyword(word);
    }

    match first {
        'e' | 'E' => {
            let rest = &after[1..];
            let rest = rest.strip_prefix(['+', '-']).unwrap_or(rest);
            let digits = rest.trim_start_matches(|c: char| c.is_ascii_digit() || c == '_');
            digits.len() < rest.len() && !digits.starts_with(char::is_alphabetic)
        }
        'j' | 'J' => word.len() == 1,
        '_' => after[1..].starts_with(|c: char| c.is_ascii_digit()),
        _ => false,
    }
}

/// Both sides of a decimal point have a digit in the canonical spelling.
pub(crate) fn decimal(mut written: String) -> String {
    if written.starts_with('.') {
        written.insert(0, '0');
    }
    if let Some(at) = written.find('.') {
        if !written[at + 1..].starts_with(|c: char| c.is_ascii_digit()) {
            written.insert(at + 1, '0');
        }
    }
    written
}
