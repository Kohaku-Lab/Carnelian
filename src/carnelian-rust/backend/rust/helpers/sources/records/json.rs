//! Dynamic JSON values on the same stream as typed values.

use super::Json;
use carnelian_std::{FieldError, FromRow, JsonReader, JsonToken, JsonWriter, ToRow};

impl FromRow for Json {
    /// Reads one JSON value of any kind.
    fn from_row(reader: &mut JsonReader<'_>, _: usize, token: JsonToken<'_>) -> Result<Self, FieldError> {
        Ok(match token {
            JsonToken::Null => Self::Null,
            JsonToken::Bool(value) => Self::Bool { value },
            JsonToken::Int(value) => Self::Int { value },
            JsonToken::Float(value) => Self::Float { value },
            JsonToken::Text(value) => Self::Text { value: value.into_owned() },
            JsonToken::List => Self::List { items: reader.items()? },
            JsonToken::Object => Self::Object { fields: reader.fields()? },
        })
    }
}

impl ToRow for Json {
    /// Writes a value without converting the document to a different representation.
    fn to_row(&self, out: &mut JsonWriter) {
        match self {
            Self::Null => out.null(),
            Self::Bool { value } => value.to_row(out),
            Self::Int { value } => value.to_row(out),
            Self::Float { value } => value.to_row(out),
            Self::Text { value } => value.to_row(out),
            Self::List { items } => items.to_row(out),
            Self::Object { fields } => fields.to_row(out),
        }
    }
}

/// Reads a whole document and locates a malformed value in the original text.
pub fn document<T: FromRow>(text: &str, typed: bool, allow_extra: bool) -> Result<T, super::JsonError> {
    JsonReader::parse(text, typed, allow_extra).map_err(|error| {
        let (line, column) = error.location(text);
        super::JsonError::new(line, column, error.to_string())
    })
}
