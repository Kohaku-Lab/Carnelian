//! A problem at a byte offset and the path to a malformed field.

use std::borrow::Cow;
use std::fmt;

/// The syntax or value error encountered while reading a document.
#[derive(Debug)]
pub struct FieldError(Box<Problem>);

/// The location and description assembled on the way out of a failed read.
#[derive(Debug)]
struct Problem {
    at: usize,
    path: String,
    message: Cow<'static, str>,
    kind: Kind,
}

/// How a location and a description combine.
#[derive(Debug)]
enum Kind {
    Syntax,
    Value,
    Duplicate,
}

impl FieldError {
    /// Whether the document was rejected for the shape of the target type.
    pub(super) fn is_mismatch(&self) -> bool {
        matches!(self.0.kind, Kind::Value)
    }

    /// A malformed document at a specific byte.
    #[cold]
    pub(super) fn syntax(at: usize, message: &'static str) -> Self {
        Self(Box::new(Problem {
            at,
            path: String::new(),
            message: message.into(),
            kind: Kind::Syntax,
        }))
    }

    /// A value of the wrong type, or a missing or unexpected field.
    #[cold]
    pub(super) fn value(at: usize, message: impl Into<Cow<'static, str>>) -> Self {
        Self(Box::new(Problem {
            at,
            path: String::new(),
            message: message.into(),
            kind: Kind::Value,
        }))
    }

    /// A key that already occurred in this object.
    #[cold]
    pub(super) fn duplicate(at: usize) -> Self {
        let mut error = Self::syntax(at, "duplicate field");
        error.0.kind = Kind::Duplicate;
        error
    }

    /// Prepends the name of the enclosing field.
    #[cold]
    pub(super) fn field(mut self, name: &str) -> Self {
        if !matches!(self.0.kind, Kind::Syntax) {
            let ordinary =
                !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_');
            let part = if ordinary { format!(".{name}") } else { format!("[{name:?}]") };
            self.0.path.insert_str(0, &part);
        }
        self
    }

    /// Prepends the index in the enclosing list.
    #[cold]
    pub(super) fn index(mut self, at: usize) -> Self {
        if !matches!(self.0.kind, Kind::Syntax) {
            self.0.path.insert_str(0, &format!("[{at}]"));
        }
        self
    }

    /// The one-based line and character column in the original text.
    pub fn location(&self, text: &str) -> (i64, i64) {
        let before = &text[..self.0.at];
        let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
        let column = before.rsplit('\n').next().unwrap().chars().count() + 1;
        (line as i64, column as i64)
    }
}

impl fmt::Display for FieldError {
    /// The path, expected type and offending value.
    fn fmt(&self, out: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.0.path.trim_start_matches('.');
        let path = if path.is_empty() { "value" } else { path };
        let message = &self.0.message;
        match self.0.kind {
            Kind::Syntax => out.write_str(message),
            Kind::Value => write!(out, "{path}: {message}"),
            Kind::Duplicate => write!(out, "{message} {path}"),
        }
    }
}
