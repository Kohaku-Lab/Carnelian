//! One CSV record at a time, with physical line and character positions.

use std::borrow::Cow;

/// The line, column and description of a malformed field.
pub type CsvError = (i64, i64, String);

/// A field and its location in the original text.
pub(super) struct Cell<'a> {
    pub text: &'a str,
    pub quote: Option<char>,
    pub line: i64,
    pub column: i64,
}

impl Cell<'_> {
    /// Undoubles internal quotes when the field is used.
    pub fn value(&self) -> Cow<'_, str> {
        let Some(ch) = self.quote.filter(|&ch| self.text.contains(ch)) else {
            return Cow::Borrowed(self.text);
        };
        let mut text = String::with_capacity(self.text.len());
        let mut chars = self.text.chars();

        while let Some(one) = chars.next() {
            text.push(one);
            if one == ch {
                chars.next();
            }
        }
        Cow::Owned(text)
    }
}

/// A cursor over a CSV document with a reusable buffer for the current row.
pub struct CsvReader<'a> {
    rest: &'a str,
    delimiter: char,
    quote: char,
    line: i64,
    column: i64,
    pub(super) cells: Vec<Cell<'a>>,
}

impl<'a> CsvReader<'a> {
    /// Starts at the first character after an optional byte order mark.
    pub fn new(text: &'a str, delimiter: &str, quote: &str) -> Self {
        Self {
            rest: text.strip_prefix('\u{feff}').unwrap_or(text),
            delimiter: delimiter.chars().next().unwrap(),
            quote: quote.chars().next().unwrap(),
            line: 1,
            column: 1,
            cells: Vec::new(),
        }
    }

    /// Reads rows of strings and the line where each starts.
    pub fn rows(mut self) -> Result<(Vec<Vec<String>>, Vec<i64>), CsvError> {
        let mut rows = Vec::new();
        let mut starts = Vec::new();
        while !self.rest.is_empty() {
            starts.push(self.line);
            self.row()?;
            rows.push(self.cells.iter().map(|cell| cell.value().into_owned()).collect());
        }
        Ok((rows, starts))
    }

    /// Reads one row, distinguishing blank lines from quoted empty fields.
    pub(super) fn row(&mut self) -> Result<Option<(i64, i64)>, CsvError> {
        self.cells.clear();
        if self.rest.is_empty() {
            return Ok(None);
        }

        if !self.rest.starts_with(['\r', '\n']) {
            loop {
                let (line, column) = (self.line, self.column);
                let quote = self.rest.starts_with(self.quote).then_some(self.quote);
                let text = if quote.is_some() { self.quoted()? } else { self.plain()? };
                self.cells.push(Cell { text, quote, line, column });
                if !self.rest.starts_with(self.delimiter) {
                    break;
                }
                self.advance();
            }
        }

        let end = (self.line, self.column);
        if let Some(rest) = self.rest.strip_prefix('\r') {
            if !rest.starts_with('\n') {
                return Err((self.line, self.column, "expected LF after CR".into()));
            }
            self.rest = rest;
        }
        if !self.rest.is_empty() {
            if !self.rest.starts_with('\n') {
                return Err((
                    self.line,
                    self.column,
                    "unexpected character after closing quote".into(),
                ));
            }
            self.advance();
        }
        Ok(Some(end))
    }

    /// Advances one Unicode character and keeps track of embedded line breaks.
    fn advance(&mut self) -> char {
        let ch = self.rest.chars().next().unwrap();
        self.rest = &self.rest[ch.len_utf8()..];
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        ch
    }

    /// Reads up to a field or row separator.
    fn plain(&mut self) -> Result<&'a str, CsvError> {
        let start = self.rest;
        while let Some(ch) = self.rest.chars().next() {
            if ch == self.delimiter || matches!(ch, '\r' | '\n') {
                break;
            }
            if ch == self.quote {
                return Err((self.line, self.column, "unexpected quote in unquoted field".into()));
            }
            self.advance();
        }
        Ok(&start[..start.len() - self.rest.len()])
    }

    /// Reads through the closing quote, skipping pairs of internal quotes.
    fn quoted(&mut self) -> Result<&'a str, CsvError> {
        self.advance();
        let start = self.rest;

        while !self.rest.is_empty() {
            if self.advance() != self.quote {
                continue;
            }
            if !self.rest.starts_with(self.quote) {
                return Ok(&start[..start.len() - self.rest.len() - self.quote.len_utf8()]);
            }
            self.advance();
        }
        Err((self.line, self.column, "unclosed quoted field".into()))
    }
}
