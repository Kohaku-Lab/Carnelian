//! Dynamic JSON values on the same stream as typed values.

use super::Json;
use carnelian_std::{FieldError, FromJson, JsonReader, JsonToken, JsonWriter, ToJson};

impl FromJson for Json {
    /// Reads one JSON value of any kind.
    fn from_json(reader: &mut JsonReader<'_>, at: usize, token: JsonToken<'_>) -> Result<Self, FieldError> {
        Ok(match token {
            JsonToken::Null => Self::Null,
            JsonToken::Bool(value) => Self::Bool { value },
            JsonToken::Int(_) => Self::Int { value: i64::from_json(reader, at, token)? },
            JsonToken::Float(_) => Self::Float { value: f64::from_json(reader, at, token)? },
            JsonToken::Text(value) => Self::Text { value: value.into_owned() },
            JsonToken::List => Self::List { items: FromJson::from_json(reader, at, token)? },
            JsonToken::Object => Self::Object { fields: FromJson::from_json(reader, at, token)? },
        })
    }
}

impl ToJson for Json {
    /// Writes a value without converting the document to a different representation.
    fn to_json(&self, out: &mut JsonWriter) {
        match self {
            Self::Null => out.null(),
            Self::Bool { value } => value.to_json(out),
            Self::Int { value } => value.to_json(out),
            Self::Float { value } => value.to_json(out),
            Self::Text { value } => value.to_json(out),
            Self::List { items } => items.to_json(out),
            Self::Object { fields } => fields.to_json(out),
        }
    }
}

/// Reads a whole document and locates a malformed value in the original text.
pub fn document<T: FromJson>(text: &str, typed: bool, allow_extra: bool) -> Result<T, super::JsonError> {
    JsonReader::parse(text, typed, allow_extra).map_err(|error| {
        let (line, column) = error.location(text);
        super::JsonError::new(line, column, error.to_string(), String::new())
    })
}
