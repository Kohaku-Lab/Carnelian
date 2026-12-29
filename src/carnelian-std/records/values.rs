//! Scalar and container values exchanged with typed records.

use super::FieldError;
use crate::Dict;

/// One value in a document, including nested objects.
#[derive(Clone, Debug)]
pub enum Record {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Text(String),
    List(Vec<Record>),
    Object(Dict<String, Record>),
}

impl Record {
    /// A bounded description of a value that cannot be read as the requested type.
    pub fn expected(&self, ty: &str) -> FieldError {
        let found = match self {
            Self::Null => "null".to_owned(),
            Self::Bool(n) => n.to_string(),
            Self::Int(n) => n.to_string(),
            Self::Float(n) => format!("{n:?}"),
            Self::Text(text) => format!("{:?}", text.chars().take(64).collect::<String>()),
            Self::List(_) => "list".to_owned(),
            Self::Object(_) => "object".to_owned(),
        };

        FieldError::new(format!("expected {ty}, got {found}"))
    }
}

/// A value that can be read from a record.
pub trait FromRow: Sized {
    /// Reads one value with the caller's policy for unknown fields.
    fn from_row(value: &Record, allow_extra: bool) -> Result<Self, FieldError>;

    /// The value of an absent field without a declared default.
    fn missing() -> Result<Self, FieldError> {
        Err(FieldError::new("missing required field".to_owned()))
    }
}

/// A value that can be written as a record.
pub trait ToRow {
    /// Writes one value, including all of its public fields.
    fn to_row(&self) -> Record;
}

/// Conversions for the scalar types of a document.
macro_rules! scalar {
    ($ty:ty, $kind:ident, $name:literal) => {
        impl FromRow for $ty {
            fn from_row(value: &Record, _: bool) -> Result<Self, FieldError> {
                match value {
                    Record::$kind(v) => Ok(v.clone()),
                    _ => Err(value.expected($name)),
                }
            }
        }

        impl ToRow for $ty {
            fn to_row(&self) -> Record {
                Record::$kind(self.clone())
            }
        }
    };
}

scalar!(String, Text, "str");
scalar!(bool, Bool, "bool");
scalar!(i64, Int, "int");

impl FromRow for f64 {
    /// Reads a number, promoting integers to floats.
    fn from_row(value: &Record, _: bool) -> Result<Self, FieldError> {
        match value {
            Record::Float(n) => Ok(*n),
            Record::Int(n) => Ok(*n as f64),
            _ => Err(value.expected("float")),
        }
    }
}

impl ToRow for f64 {
    /// Writes a floating-point number.
    fn to_row(&self) -> Record {
        Record::Float(*self)
    }
}

impl<T: FromRow> FromRow for Option<T> {
    /// Reads a nullable value.
    fn from_row(value: &Record, allow_extra: bool) -> Result<Self, FieldError> {
        match value {
            Record::Null => Ok(None),
            _ => T::from_row(value, allow_extra).map(Some),
        }
    }

    /// An absent optional field is None.
    fn missing() -> Result<Self, FieldError> {
        Ok(None)
    }
}

impl<T: ToRow> ToRow for Option<T> {
    /// Writes null for an absent value.
    fn to_row(&self) -> Record {
        self.as_ref().map_or(Record::Null, ToRow::to_row)
    }
}

impl<T: FromRow> FromRow for Vec<T> {
    /// Reads a list and names the index of a malformed item.
    fn from_row(value: &Record, allow_extra: bool) -> Result<Self, FieldError> {
        let Record::List(items) = value else { return Err(value.expected("list")) };
        items
            .iter()
            .enumerate()
            .map(|(i, v)| T::from_row(v, allow_extra).map_err(|e| e.index(items, i)))
            .collect()
    }
}

impl<T: ToRow> ToRow for Vec<T> {
    /// Writes all items in order.
    fn to_row(&self) -> Record {
        Record::List(self.iter().map(ToRow::to_row).collect())
    }
}

impl<T: FromRow> FromRow for Dict<String, T> {
    /// Reads an object with text keys.
    fn from_row(value: &Record, allow_extra: bool) -> Result<Self, FieldError> {
        let Record::Object(fields) = value else { return Err(value.expected("object")) };
        fields
            .iter()
            .map(|(k, v)| {
                let item = T::from_row(v, allow_extra).map_err(|e| e.field(fields, k))?;
                Ok((k.clone(), item))
            })
            .collect()
    }
}

impl<T: ToRow> ToRow for Dict<String, T> {
    /// Writes the keys and values in insertion order.
    fn to_row(&self) -> Record {
        Record::Object(self.iter().map(|(key, v)| (key.clone(), v.to_row())).collect())
    }
}

impl<T: FromRow> FromRow for Box<T> {
    /// Reads a boxed recursive field.
    fn from_row(value: &Record, allow_extra: bool) -> Result<Self, FieldError> {
        T::from_row(value, allow_extra).map(Box::new)
    }
}

impl<T: ToRow> ToRow for Box<T> {
    /// Writes the value held in the box.
    fn to_row(&self) -> Record {
        self.as_ref().to_row()
    }
}
