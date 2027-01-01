//! Conversions from JSON tokens to the types of a record.

use std::cell::RefCell;
use std::rc::Rc;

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

/// A scalar read from a JSON token.
macro_rules! read {
    ($ty:ty, $name:literal, $start:ident, $($pattern:pat => $value:expr),+ $(,)?) => {
        impl FromJson for $ty {
            fn from_json(_: &mut JsonReader<'_>, $start: usize, token: JsonToken<'_>) -> Result<Self, FieldError> {
                match token {
                    $($pattern => Ok($value),)+
                    other => Err(other.expected($start, $name)),
                }
            }
        }
    };
}

/// A number without a point or exponent must fit in an int for ordinary JSON.
fn integer(word: &str, at: usize) -> Result<i64, FieldError> {
    word.parse().map_err(|_| FieldError::syntax(at, "this does not fit into an int"))
}

read!(String, "str", at, JsonToken::Text(s) => s.into_owned());
read!(bool, "bool", at, JsonToken::Bool(b) => b);
read!(i64, "int", at, JsonToken::Int(n) => integer(n, at)?);
read!(i32, "i32", at,
    JsonToken::Int(n) => n.parse().map_err(|_| FieldError::syntax(at, "this does not fit into i32"))?,
);
read!(f32, "f32", at,
    JsonToken::Int(n) | JsonToken::Float(n) => n.parse::<f32>().ok().filter(|n| n.is_finite())
        .ok_or_else(|| FieldError::syntax(at, "this does not fit into f32"))?,
);
read!(f64, "float", at,
    JsonToken::Int(n) | JsonToken::Float(n) => n.parse::<f64>().ok().filter(|n| n.is_finite())
        .ok_or_else(|| FieldError::syntax(at, "this does not fit into a float"))?,
);

#[cfg(feature = "bigint")]
read!(crate::bigint::BigInt, "bigint", at, JsonToken::Int(n) => crate::bigint::literal(n, 10));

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

impl<T: FromJson> FromJson for Rc<RefCell<T>> {
    /// Reads a shared value into a new cell.
    fn from_json(
        reader: &mut JsonReader<'_>,
        start: usize,
        token: JsonToken<'_>,
    ) -> Result<Self, FieldError> {
        let value = T::from_json(reader, start, token)?;
        Ok(Rc::new(RefCell::new(value)))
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
