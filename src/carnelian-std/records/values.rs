//! Conversions from JSON tokens to the types of a record.

use super::{FieldError, JsonReader, JsonToken};
use crate::Dict;

/// A value read directly from the current position in a document.
pub trait FromJson: Sized {
    /// Reads the value that begins with this token.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError>;

    /// The value of an absent field without a declared default.
    fn missing(start: usize) -> Result<Self, FieldError> {
        Err(FieldError::value(start, "missing required field"))
    }
}

/// A JSON scalar or a sequence of values of the same type.
macro_rules! read {
    ($ty:ty, $name:literal, $reader:ident, $($pattern:pat => $value:expr),+ $(,)?) => {
        impl FromJson for $ty {
            fn from_json($reader: &mut JsonReader<'_>, start: usize, token: JsonToken<'_>) -> Result<Self, FieldError> {
                match token {
                    $($pattern => Ok($value),)+
                    other => Err(other.expected(start, $name)),
                }
            }
        }
    };
}

read!(String, "str", _reader, JsonToken::Text(s) => s.into_owned());
read!(bool, "bool", _reader, JsonToken::Bool(b) => b);
read!(i64, "int", _reader, JsonToken::Int(n) => n);
read!(f64, "float", _reader, JsonToken::Int(n) => n as f64, JsonToken::Float(n) => n);

impl<T: FromJson> FromJson for Option<T> {
    /// Reads a nullable value.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        match token {
            JsonToken::Null => Ok(None),
            _ => T::from_json(reader, start, token).map(Some),
        }
    }

    /// An absent optional field is None.
    fn missing(_: usize) -> Result<Self, FieldError> {
        Ok(None)
    }
}

impl<T: FromJson> FromJson for Vec<T> {
    /// Reads one JSON list.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        match token {
            JsonToken::List => reader.items(),
            _ => Err(token.expected(start, "list")),
        }
    }
}

impl<T: FromJson> FromJson for Dict<String, T> {
    /// Reads an object with text keys.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        match token {
            JsonToken::Object => reader.fields(),
            _ => Err(token.expected(start, "object")),
        }
    }
}

impl<T: FromJson> FromJson for Box<T> {
    /// Reads a boxed recursive field.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        T::from_json(reader, start, token).map(Box::new)
    }
}
