//! JSON values and records.

use super::Json;
use carnelian_std::{Record, ToRow};

impl carnelian_std::FromRow for Json {
    /// Keeps a field in its original JSON shape.
    fn from_row(value: &Record, _: bool) -> Result<Self, carnelian_std::FieldError> {
        Ok(Self::from(value.clone()))
    }
}

impl ToRow for Json {
    /// The fields and values of this JSON document.
    fn to_row(&self) -> Record {
        match self {
            Self::Null => Record::Null,
            Self::Bool { value } => Record::Bool(*value),
            Self::Int { value } => Record::Int(*value),
            Self::Float { value } => Record::Float(*value),
            Self::Text { value } => Record::Text(value.clone()),
            Self::List { items } => items.to_row(),
            Self::Object { fields } => fields.to_row(),
        }
    }
}

impl From<Record> for Json {
    /// The JSON document for a typed value.
    fn from(value: Record) -> Self {
        match value {
            Record::Null => Self::Null,
            Record::Bool(value) => Self::Bool { value },
            Record::Int(value) => Self::Int { value },
            Record::Float(value) => Self::Float { value },
            Record::Text(value) => Self::Text { value },
            Record::List(values) => Self::List { items: values.into_iter().map(Self::from).collect() },
            Record::Object(values) => Self::Object {
                fields: values.into_iter().map(|(k, v)| (k, Self::from(v))).collect(),
            },
        }
    }
}
