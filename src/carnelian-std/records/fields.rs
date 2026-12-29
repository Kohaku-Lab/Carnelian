//! Field names, defaults and paths to bad input.

use super::{FromRow, Record};
use crate::Dict;

/// What is wrong with a value and how to reach it.
#[derive(Debug)]
pub struct FieldError {
    /// Position of the offending value in document order, starting at zero.
    pub position: usize,
    path: String,
    problem: String,
}

impl FieldError {
    /// An error in the current value.
    pub fn new(problem: String) -> Self {
        Self { position: 0, path: String::new(), problem }
    }

    /// Identifies the field containing the error.
    pub fn field(mut self, fields: &Dict<String, Record>, name: &str) -> Self {
        if fields.contains_key(name) {
            let before = fields.iter().take_while(|(key, _)| *key != name);
            self.position += 1 + before.map(|(_, value)| value.count()).sum::<usize>();
        }

        self.path = if !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            format!(".{name}{}", self.path)
        } else {
            format!("[{name:?}]{}", self.path)
        };
        self
    }

    /// Identifies the item containing the error.
    pub fn index(mut self, items: &[Record], at: usize) -> Self {
        self.position += 1 + items[..at].iter().map(Record::count).sum::<usize>();
        self.path = format!("[{at}]{}", self.path);
        self
    }
}

impl std::fmt::Display for FieldError {
    /// The path, expected type and offending value.
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let path = self.path.strip_prefix('.').unwrap_or(&self.path);
        let path = if path.is_empty() { "value" } else { path };
        write!(out, "{path}: {}", self.problem)
    }
}

/// The fields of one object or row, by name.
pub struct Row<'a> {
    fields: &'a Dict<String, Record>,
    allow_extra: bool,
}

impl Record {
    /// The number of values in this subtree, including its root.
    fn count(&self) -> usize {
        1 + match self {
            Self::List(items) => items.iter().map(Self::count).sum::<usize>(),
            Self::Object(fields) => fields.values().map(Self::count).sum(),
            _ => 0,
        }
    }

    /// Opens a record for reading and checks its names in strict mode.
    pub fn row(&self, names: &[&str], allow_extra: bool) -> Result<Row<'_>, FieldError> {
        let Self::Object(fields) = self else { return Err(self.expected("object")) };
        if !allow_extra {
            if let Some(key) = fields.keys().find(|key| !names.contains(&key.as_str())) {
                return Err(FieldError::new("unexpected field".into()).field(fields, key));
            }
        }

        Ok(Row { fields, allow_extra })
    }
}

impl Row<'_> {
    /// Reads the field or supplies None for an absent optional field.
    pub fn get<T: FromRow>(&self, name: &str) -> Result<T, FieldError> {
        match self.fields.get(name) {
            Some(value) => T::from_row(value, self.allow_extra),
            None => T::missing(),
        }
        .map_err(|e| e.field(self.fields, name))
    }

    /// Uses a fresh default for an absent field, not for an explicit null.
    pub fn get_or<T: FromRow>(
        &self,
        name: &str,
        default: impl FnOnce() -> T,
    ) -> Result<T, FieldError> {
        if self.fields.contains_key(name) {
            self.get(name)
        } else {
            Ok(default())
        }
    }
}
