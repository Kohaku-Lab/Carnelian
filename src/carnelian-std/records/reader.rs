//! A cursor over a borrowed JSON document.

use std::borrow::Cow;
use std::collections::HashSet;

use super::{FieldError, FromJson, JsonToken};
use crate::Dict;

/// One document and the position of its next value.
pub struct JsonReader<'a> {
    pub(super) text: &'a str,
    pub(super) at: usize,
    depth: usize,
    typed: bool,
    allow_extra: bool,
    key_at: usize,
}

impl<'a> JsonReader<'a> {
    /// Reads exactly one value, checking the end of the document.
    pub fn parse<T: FromJson>(
        text: &'a str,
        typed: bool,
        allow_extra: bool,
    ) -> Result<T, FieldError> {
        let mut reader = Self { text, at: 0, depth: 0, typed, allow_extra, key_at: 0 };
        let result = reader.read().map_err(|error| {
            if error.is_mismatch() {
                // Report malformed JSON before mismatched field types.
                if let Err(syntax) = Self::parse::<()>(text, true, true) {
                    return syntax;
                }
            }
            error
        })?;

        reader.space();

        if reader.at != text.len() {
            return Err(reader.error("there is something behind the value"));
        }
        Ok(result)
    }

    /// Describes a syntax error at the cursor.
    pub(super) fn error(&self, message: &'static str) -> FieldError {
        FieldError::syntax(self.at, message)
    }

    /// The next byte, or zero at the end.
    pub(super) fn peek(&self) -> u8 {
        self.text.as_bytes().get(self.at).copied().unwrap_or(0)
    }

    /// Consumes the next byte if it is the one requested.
    pub(super) fn take(&mut self, byte: u8) -> bool {
        if self.peek() != byte {
            return false;
        }
        self.at += 1;
        true
    }

    /// Skips the four kinds of whitespace in JSON.
    fn space(&mut self) {
        while matches!(self.peek(), b' ' | b'\t' | b'\r' | b'\n') {
            self.at += 1;
        }
    }

    /// Reads the next value directly into its destination type.
    fn read<T: FromJson>(&mut self) -> Result<T, FieldError> {
        self.space();
        if self.depth > 128 {
            return Err(self.error("more than 128 values stand in each other"));
        }

        let start = self.at;
        let token = self.token()?;
        T::from_json(self, start, token)
    }

    /// Reads a named field once, distinguishing a missing field from null.
    pub fn field<T: FromJson>(&mut self, slot: &mut Option<T>) -> Result<bool, FieldError> {
        if slot.is_some() {
            return Err(FieldError::duplicate(self.key_at));
        }
        *slot = Some(self.read()?);
        Ok(true)
    }

    /// Gives a field its value or reports its absence at the start of the object.
    pub fn required<T: FromJson>(
        value: Option<T>,
        start: usize,
        key: &str,
    ) -> Result<T, FieldError> {
        match value {
            Some(item) => Ok(item),
            None => T::missing(start).map_err(|error| error.field(key)),
        }
    }

    /// Visits each object field, skipping values not consumed by the visitor.
    pub fn object(
        &mut self,
        mut visit: impl FnMut(&mut Self, &str) -> Result<bool, FieldError>,
    ) -> Result<(), FieldError> {
        self.space();
        if self.take(b'}') {
            return Ok(());
        }

        self.depth += 1;
        let mut ignored = HashSet::new();
        loop {
            let key = self.key()?;
            let known = visit(self, &key).map_err(|error| error.field(&key))?;
            if !known {
                if !self.allow_extra {
                    return Err(FieldError::value(self.at, "unexpected field").field(&key));
                }
                self.skip_extra(key, &mut ignored)?;
            }

            self.space();
            if self.take(b'}') {
                self.depth -= 1;
                return Ok(());
            }
            if !self.take(b',') {
                return Err(self.error("`,` or `}` is missing"));
            }
        }
    }

    /// Reads a field name and the separator before its value.
    fn key(&mut self) -> Result<Cow<'a, str>, FieldError> {
        self.space();
        if self.peek() != b'"' {
            return Err(self.error("the name of a field is missing, which is a text"));
        }
        self.key_at = self.at;
        let key = self.string()?;

        self.space();
        if !self.take(b':') {
            return Err(self.error("`:` is missing"));
        }
        self.space();
        Ok(key)
    }

    /// Validates the value of an ignored field and rejects duplicate names.
    fn skip_extra(
        &mut self,
        key: Cow<'a, str>,
        seen: &mut HashSet<Cow<'a, str>>,
    ) -> Result<(), FieldError> {
        if seen.contains(&key) {
            return Err(FieldError::duplicate(self.key_at).field(&key));
        }
        self.read::<()>().map_err(|error| error.field(&key))?;
        seen.insert(key);
        Ok(())
    }

    /// Reads all named fields of an object into an ordered dictionary.
    pub fn fields<T: FromJson>(&mut self) -> Result<Dict<String, T>, FieldError> {
        let mut fields = Dict::with_capacity(4);
        self.object(|reader, key| {
            if reader.typed && fields.contains_key(key) {
                return Err(FieldError::duplicate(reader.key_at));
            }
            fields.insert(key.to_owned(), reader.read()?);
            Ok(true)
        })?;
        Ok(fields)
    }

    /// Reads a list into its final vector.
    pub fn items<T: FromJson>(&mut self) -> Result<Vec<T>, FieldError> {
        let mut items = Vec::new();
        self.space();
        if self.take(b']') {
            return Ok(items);
        }

        self.depth += 1;
        loop {
            let item = self.read().map_err(|error| error.index(items.len()))?;
            items.push(item);

            self.space();
            if self.take(b']') {
                self.depth -= 1;
                return Ok(items);
            }
            if !self.take(b',') {
                return Err(self.error("`,` or `]` is missing"));
            }
        }
    }
}

impl FromJson for () {
    /// Consumes a valid value without retaining it.
    fn from_json(
        reader: &mut JsonReader<'_>,
        _: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        match token {
            JsonToken::List => reader.items::<()>().map(drop),
            JsonToken::Object => reader.object(|_, _| Ok(false)),
            _ => Ok(()),
        }
    }
}
