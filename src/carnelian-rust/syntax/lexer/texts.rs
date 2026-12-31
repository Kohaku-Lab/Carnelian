//! Texts in quotes.

use crate::syntax::lexer::scan::Lexer;
use crate::syntax::token::{Kind, Token};

impl Lexer<'_> {
    /// Reads a text that begins with `quote` and ends with the same.
    pub fn quoted(&mut self, quote: char) {
        let start = self.at;
        if self.rest().starts_with(&quote.to_string().repeat(3)) {
            return self.long(quote);
        }

        let mut text = String::new();
        self.at += 1;

        loop {
            match self.next() {
                None | Some('\n') => {
                    return self
                        .wrong(start, format!("the text does not end; `{quote}` is missing"))
                }

                Some('\\') => text.extend(self.escaped()),
                Some(one) => {
                    self.at += one.len_utf8();
                    if one == quote {
                        break;
                    }
                    text.push(one);
                }
            }
        }

        self.push(Kind::Text(text), start);
    }

    /// Reads `r"..."`, in which a backslash is one like any other letter. A quote behind it does not end
    /// the text.
    pub fn raw(&mut self) {
        let start = self.at;
        self.at += 1;
        let one = self.next().unwrap_or('"').to_string();
        let three = one.repeat(3);
        let mark = if self.rest().starts_with(&three) { three } else { one };
        self.at += mark.len();

        let begin = self.at;
        while !self.rest().starts_with(&mark) {
            let is_escaped = self.next() == Some('\\');
            self.at += usize::from(is_escaped);

            match self.next() {
                None => {
                    return self.wrong(start, format!("the text does not end; `{mark}` is missing"))
                }
                Some('\n') if mark.len() == 1 => {
                    return self.wrong(start, format!("the text does not end; `{mark}` is missing"))
                }
                Some(one) => self.at += one.len_utf8(),
            }
        }

        let text = self.text[begin..self.at].to_owned();
        self.at += mark.len();
        self.push(Kind::Text(text), start);
    }

    /// Reads `b"..."`.
    pub fn bytes(&mut self) {
        let start = self.at;
        self.at += 1;
        let quote = self.next().unwrap_or('"');
        self.quoted(quote);

        // A character of the text is one byte.
        let Some(Token { kind: Kind::Text(text), span }) = self.tokens.last_mut() else {
            return;
        };

        let bytes = text.chars().map(|one| u8::try_from(u32::from(one)));
        let made = bytes.collect::<Result<Vec<u8>, _>>();
        span.start = start;
        let is_wrong = made.is_err();
        let made = Kind::Bytes(made.unwrap_or_default());
        if let Some(last) = self.tokens.last_mut() {
            last.kind = made;
        }
        if is_wrong {
            self.wrong(start, "bytes are written with letters of ASCII, and `\\xff` for others");
        }
    }

    /// Reads a text between three quotes, which may have several lines.
    fn long(&mut self, quote: char) {
        let start = self.at;
        let mark = quote.to_string().repeat(3);
        let mut text = String::new();
        self.at += mark.len();

        while !self.rest().starts_with(&mark) {
            match self.next() {
                None => {
                    return self.wrong(start, format!("the text does not end; `{mark}` is missing"))
                }

                // A backslash at the end of a line joins it to the next one.
                Some('\\') if self.rest()[1..].starts_with('\n') => self.at += 2,
                Some('\\') => text.extend(self.escaped()),
                Some(one) => {
                    self.at += one.len_utf8();
                    text.push(one);
                }
            }
        }

        self.at += mark.len();
        self.push(Kind::Text(text), start);
    }

    /// Reads the literal segments and values of `f"..."` and `t"..."`.
    pub fn formatted(&mut self) {
        let start = self.at;
        let template = self.next() == Some('t');
        let quote = self.rest().as_bytes()[1] as char;
        let long = self.rest()[1..].starts_with(&quote.to_string().repeat(3));
        if long && !template {
            self.at += 1;
            self.long(quote);
            return self.wrong(start, "a text with values in it stands on one line");
        }

        let mark = &self.text[start + 1..start + if long { 4 } else { 2 }];
        self.at += 1 + mark.len();
        self.push(if template { Kind::TemplateBegin } else { Kind::FormatBegin }, start);

        loop {
            let text = self.at;
            let read = self.plain_part(mark);
            if !read.is_empty() {
                self.push(Kind::Text(read), text);
            }

            let here = self.at;
            match self.next() {
                Some('{') => {
                    self.at += 1;
                    self.push(Kind::FormatOpen, here);
                    if !self.value_part(here) && matches!(self.next(), None | Some('\n')) {
                        return self.push(Kind::FormatEnd, self.at);
                    }
                }

                _ if self.rest().starts_with(mark) => {
                    self.at += mark.len();
                    return self.push(Kind::FormatEnd, here);
                }

                _ => {
                    self.wrong(start, format!("the text does not end; `{mark}` is missing"));
                    return self.push(Kind::FormatEnd, here);
                }
            }
        }
    }

    /// Reads the text up to a value or to the end. `{{` and `}}` stand for one brace.
    fn plain_part(&mut self, mark: &str) -> String {
        let mut text = String::new();

        while let Some(one) = self.next() {
            if self.rest().starts_with(mark) || (mark.len() == 1 && one == '\n') {
                break;
            }
            if one == '\\' {
                text.extend(self.escaped());
                continue;
            }

            let is_double = self.rest()[one.len_utf8()..].starts_with(one);
            if one == '{' && !is_double {
                break;
            }
            if one == '}' && !is_double {
                self.wrong(self.at, "a `}` in such a text is written `}}`");
            }

            self.at += one.len_utf8() * if is_double && "{}".contains(one) { 2 } else { 1 };
            text.push(one);
        }

        text
    }

    /// Reads the tokens of a value, and what stands behind its `:`. `start` is where its `{` is. Gives
    /// whether it ends.
    fn value_part(&mut self, start: usize) -> bool {
        let around = self.open;

        while !matches!(self.next(), None | Some('\n')) {
            let is_mark = self.rest().starts_with(['!', '=']) && !self.rest()[1..].starts_with('=');
            let is_end = is_mark || matches!(self.next(), Some('}' | ':'));
            let is_over = self.open == around && is_end;
            if is_over || self.is_last_quote() || !self.piece() {
                break;
            }
            self.take_while(|one| matches!(one, ' ' | '\t'));
        }
        self.open = around;

        let here = self.at;
        let debug = if self.next() == Some('=') {
            self.at += 1;
            self.take_while(|one| matches!(one, ' ' | '\t'));
            Some(self.text[start + 1..self.at].to_owned())
        } else {
            None
        };

        let repr = self.conversion();
        let spec = (self.next() == Some(':')).then(|| {
            self.at += 1;
            self.take_while(|one| one != '}' && one != '\n')
        });

        let has_end = self.next() == Some('}');
        match has_end {
            true => self.at += 1,
            false => self.wrong(start, "the value does not end; `}` is missing"),
        }
        self.push(Kind::FormatClose { debug, repr, spec }, here);
        has_end
    }

    /// Reads the request for a representation before the width of a value.
    fn conversion(&mut self) -> bool {
        if self.next() == Some('!') {
            let start = self.at;
            let mark = self.take_while(|one| !matches!(one, ':' | '}' | '"' | '\'' | '\n'));
            if mark == "!r" {
                return true;
            }
            self.wrong(start, format!("`{mark}` cannot stand here; write `!r` or leave it out"));
        }
        false
    }

    /// Whether a quote is next that has no other one behind it on its line, and so ends a text.
    fn is_last_quote(&self) -> bool {
        let mut line = self.rest().lines().next().unwrap_or("").chars();
        let first = line.next();
        matches!(first, Some('"' | '\'')) && !line.any(|one| Some(one) == first)
    }

    /// Reads the number of a character, which has `count` digits. Its `\\` stands at `start`.
    fn coded(&mut self, start: usize, count: usize) -> Option<char> {
        let digits: String = self.rest().chars().take(count).collect();
        let code = (digits.len() == count && digits.chars().all(|one| one.is_ascii_hexdigit()))
            .then(|| u32::from_str_radix(&digits, 16).ok())
            .flatten()
            .and_then(char::from_u32);

        match code {
            Some(_) => self.at += count,
            None => self.wrong(start, format!("the number of a character has {count} digits here")),
        }
        code
    }

    /// Reads a `\\` and the character it changes.
    fn escaped(&mut self) -> Option<char> {
        let start = self.at;
        self.at += 1;
        let one = self.next().filter(|one| *one != '\n')?;
        self.at += one.len_utf8();

        let meant = match one {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            '0' => '\0',
            '\\' | '\'' | '"' => one,
            'x' => return self.coded(start, 2),

            'u' => return self.coded(start, 4),
            _ => {
                self.wrong(start, format!("`\\{one}` means nothing; a backslash is `\\\\`"));
                return None;
            }
        };

        Some(meant)
    }
}
