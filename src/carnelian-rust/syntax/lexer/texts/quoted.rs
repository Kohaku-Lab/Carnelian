//! The literal parts between quotes, including those around replacement fields.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::token::Kind;

/// The spelling rules in force between a pair of matching quotes.
struct Quotes<'a> {
    mark: &'a str,
    raw: bool,
    bytes: bool,
    fields: bool,
}

impl Lexer<'_> {
    /// One quoted literal, beginning just after the prefix.
    pub fn quoted(&mut self, start: usize, prefix: &str) {
        let quote = &self.text[self.at..self.at + 1];
        let long =
            self.rest().get(..3).is_some_and(|s| s.bytes().all(|c| c == quote.as_bytes()[0]));
        let mark = &self.text[self.at..self.at + if long { 3 } else { 1 }];
        self.at += mark.len();

        let quotes = Quotes {
            mark,
            raw: prefix.contains('r'),
            bytes: prefix.contains('b'),
            fields: prefix.contains(['f', 't']),
        };
        if quotes.fields {
            let begin = if prefix.contains('t') { Kind::TemplateBegin } else { Kind::FormatBegin };
            self.push(begin, start);
        }

        loop {
            let from = self.at;
            let text = self.plain_part(&quotes);
            let here = self.at;
            if quotes.fields {
                if !text.is_empty() {
                    self.push(Kind::Text(text), from);
                }

                if self.next() == Some('{') {
                    self.at += 1;
                    self.push(Kind::FormatOpen, here);
                    if self.value_part(here, false, quotes.raw) {
                        continue;
                    }
                    return self.push(Kind::FormatEnd, self.at);
                }

                self.end_quote(start, mark);
                return self.push(Kind::FormatEnd, here);
            }

            self.end_quote(start, mark);
            let literal = if quotes.bytes {
                Kind::Bytes(text.chars().map(|c| c as u8).collect())
            } else {
                Kind::Text(text)
            };
            return self.push(literal, start);
        }
    }

    /// The closing quote, or the location of the unclosed literal.
    fn end_quote(&mut self, start: usize, mark: &str) {
        if self.rest().starts_with(mark) {
            self.at += mark.len();
        } else {
            self.wrong(start, format!("the text does not end; `{mark}` is missing"));
        }
    }

    /// Reads text up to a field or closing quote. Doubled braces stand for one brace.
    fn plain_part(&mut self, quotes: &Quotes) -> String {
        let mut text = String::new();
        while let Some(one) = self.next() {
            if self.rest().starts_with(quotes.mark) || (quotes.mark.len() == 1 && one == '\n') {
                break;
            }

            if quotes.fields && matches!(one, '{' | '}') {
                if self.rest()[1..].starts_with(one) {
                    self.at += 1;
                } else if one == '{' {
                    break;
                } else {
                    self.wrong(self.at, "a `}` in such a text is written `}}`");
                }
            }

            if one == '\\' {
                if !quotes.raw {
                    text.extend(self.escaped(quotes.bytes));
                    continue;
                }

                self.at += 1;
                text.push(one);
                if self.rest().starts_with(['\\', '\n'])
                    || self.rest().starts_with(&quotes.mark[..1])
                {
                    text.extend(self.next());
                    self.at += 1;
                }
                continue;
            }

            self.at += one.len_utf8();
            if quotes.bytes && !one.is_ascii() {
                self.wrong(
                    self.at - one.len_utf8(),
                    "bytes are written with letters of ASCII, and `\\xff` for others",
                );
            } else if one == '\0' {
                self.wrong(self.at - 1, "write `\\x00` for a zero byte");
            } else {
                text.push(one);
            }
        }

        text
    }

    /// Reads the tokens of a field and the specification behind its colon.
    pub(in crate::syntax::lexer) fn value_part(
        &mut self,
        start: usize,
        nested: bool,
        raw: bool,
    ) -> bool {
        let around = self.open;
        loop {
            self.take_while(|one| matches!(one, ' ' | '\t' | '\n'));
            if self.next() == Some('#') {
                self.take_while(|c| c != '\n');
                continue;
            }

            let is_mark = self.rest().starts_with(['!', '=']) && !self.rest()[1..].starts_with('=');
            let is_end = is_mark || matches!(self.next(), Some('}' | ':'));
            if self.next().is_none() || (self.open == around && is_end) || !self.piece() {
                break;
            }
        }
        self.open = around;

        let here = self.at;
        let debug = if self.next() == Some('=') {
            self.at += 1;
            self.take_while(|one| matches!(one, ' ' | '\t' | '\n'));
            Some(self.text[start + 1..self.at].to_owned())
        } else {
            None
        };

        let conversion = self.conversion();
        let spec = (self.next() == Some(':')).then(|| self.specification(nested, raw));
        let has_end = self.next() == Some('}');
        match has_end {
            true => self.at += 1,
            false => self.wrong(start, "the value does not end; `}` is missing"),
        }
        self.push(Kind::FormatClose { debug, conversion, spec }, here);
        has_end
    }

    /// An explicit conversion before the width of a value.
    fn conversion(&mut self) -> Option<char> {
        if self.next() != Some('!') {
            return None;
        }

        let start = self.at;
        let mark = self.take_while(|one| !matches!(one, ':' | '}' | '"' | '\'' | '\n'));
        match mark.as_str() {
            "!r" => return Some('r'),
            "!s" => return Some('s'),
            "!a" => self.wrong(
                start,
                "`!a` is not supported yet; use `!r` for a representation with Unicode characters",
            ),

            _ => {
                self.wrong(start, format!("`{mark}` cannot stand here; write `!r` or leave it out"))
            }
        }
        None
    }
}
