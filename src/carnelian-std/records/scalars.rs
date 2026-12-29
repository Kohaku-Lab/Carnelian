//! JSON numbers, literals and UTF-8 strings.

use std::borrow::Cow;

use super::{FieldError, JsonReader};

/// A scalar value or the start of a container.
pub enum JsonToken<'a> {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(Cow<'a, str>),
    List,
    Object,
}

impl JsonToken<'_> {
    /// Describes the offending value at its original location.
    #[cold]
    pub fn expected(&self, at: usize, ty: &str) -> FieldError {
        let found = match self {
            Self::Null => "null".to_owned(),
            Self::Bool(n) => n.to_string(),
            Self::Int(n) => n.to_string(),
            Self::Float(n) => format!("{n:?}"),
            Self::Text(s) => format!("{:?}", s.chars().take(64).collect::<String>()),
            Self::List => "list".to_owned(),
            Self::Object => "object".to_owned(),
        };

        FieldError::value(at, format!("expected {ty}, got {found}"))
    }
}

impl<'a> JsonReader<'a> {
    /// Reads a string, borrowing its text up to the first escape.
    pub(super) fn string(&mut self) -> Result<Cow<'a, str>, FieldError> {
        self.at += 1;
        let mut result = String::new();
        loop {
            let rest = &self.text[self.at..];
            let end = rest.as_bytes().iter().position(|&b| b == b'"' || b == b'\\' || b < 32);
            let Some(end) = end else {
                return Err(FieldError::syntax(self.text.len(), "the text has no end"));
            };
            let chunk = &rest[..end];
            self.at += end;

            if self.take(b'"') {
                if result.is_empty() {
                    return Ok(Cow::Borrowed(chunk));
                }
                result.push_str(chunk);
                return Ok(Cow::Owned(result));
            }
            if !self.take(b'\\') {
                return Err(self.error("a control character has to be written with a backslash"));
            }

            result.push_str(chunk);
            result.push(self.escape()?);
        }
    }

    /// The character behind a backslash.
    fn escape(&mut self) -> Result<char, FieldError> {
        let ch = match self.peek() {
            b'u' => return self.unicode(),
            b'b' => '\x08',
            b'f' => '\x0c',
            b'n' => '\n',
            b'r' => '\r',
            b't' => '\t',
            b @ (b'\\' | b'/' | b'"') => char::from(b),
            _ => return Err(self.error("this means nothing behind a backslash")),
        };

        self.at += 1;
        Ok(ch)
    }

    /// Reads one escaped Unicode scalar, including a UTF-16 surrogate pair.
    fn unicode(&mut self) -> Result<char, FieldError> {
        let first = self.half()?;
        if let Some(ch) = char::from_u32(first) {
            return Ok(ch);
        }
        if first >= 0xdc00 {
            return Err(self.error("this is the second half of a character, without the first"));
        }

        let missing = "the second half of a character is missing";
        if !self.take(b'\\') || self.peek() != b'u' {
            return Err(self.error(missing));
        }
        let second = self.half()?;
        if !(0xdc00..=0xdfff).contains(&second) {
            return Err(self.error(missing));
        }
        Ok(char::from_u32(0x10000 + (first - 0xd800) * 1024 + second - 0xdc00).unwrap())
    }

    /// The four hexadecimal digits following `u`.
    fn half(&mut self) -> Result<u32, FieldError> {
        self.at += 1;
        let mut code = 0;
        for _ in 0..4 {
            let digit = char::from(self.peek()).to_digit(16);
            code = 16 * code
                + digit.ok_or_else(|| self.error("four hexadecimal digits belong here"))?;
            self.at += 1;
        }
        Ok(code)
    }

    /// Consumes a run of decimal digits.
    fn digits(&mut self) -> Result<(), FieldError> {
        let start = self.at;
        while self.peek().is_ascii_digit() {
            self.at += 1;
        }
        if self.at == start {
            Err(self.error("a digit is missing"))
        } else {
            Ok(())
        }
    }

    /// Reads an exact signed integer or a finite floating-point number.
    fn number(&mut self) -> Result<JsonToken<'a>, FieldError> {
        let start = self.at;
        self.take(b'-');
        if self.take(b'0') {
            if self.peek().is_ascii_digit() {
                return Err(self.error("a number does not begin with 0"));
            }
        } else {
            self.digits()?;
        }

        let decimal = self.take(b'.');
        if decimal {
            self.digits()?;
        }
        let exponent = self.take(b'e') || self.take(b'E');
        if exponent {
            if matches!(self.peek(), b'+' | b'-') {
                self.at += 1;
            }
            self.digits()?;
        }

        let word = &self.text[start..self.at];
        if decimal || exponent {
            let value = word.parse().ok().filter(|n: &f64| n.is_finite());
            value
                .map(JsonToken::Float)
                .ok_or_else(|| FieldError::syntax(start, "this does not fit into a float"))
        } else {
            word.parse()
                .map(JsonToken::Int)
                .map_err(|_| FieldError::syntax(start, "this does not fit into an int"))
        }
    }

    /// Classifies and consumes the next value or opening bracket.
    pub(super) fn token(&mut self) -> Result<JsonToken<'a>, FieldError> {
        let (word, value, missing) = match self.peek() {
            b'"' => return self.string().map(JsonToken::Text),
            b'-' | b'0'..=b'9' => return self.number(),
            b'[' => ("[", JsonToken::List, ""),
            b'{' => ("{", JsonToken::Object, ""),
            b't' => ("true", JsonToken::Bool(true), "`true` is missing"),
            b'f' => ("false", JsonToken::Bool(false), "`false` is missing"),
            b'n' => ("null", JsonToken::Null, "`null` is missing"),
            _ => return Err(self.error("a value is missing")),
        };

        if !self.text[self.at..].starts_with(word) {
            return Err(self.error(missing));
        }
        self.at += word.len();
        Ok(value)
    }
}
