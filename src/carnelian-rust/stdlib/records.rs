//! The library entry points that read and write typed records.

/// The conversion needed by a record function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    FromJson,
    ToJson,
    FromCsv,
    ToCsv,
    FromSqlite,
    ToSqlite,
}

/// Standard types whose fields are read and written as a single text value.
pub fn field_parser(module: &str, class: &str) -> Option<&'static str> {
    match (module, class) {
        ("datetime", "Date") => Some("parse_date"),
        ("datetime", "DateTime") => Some("parse_datetime"),
        ("decimal", "Decimal") => Some("parse_decimal"),
        ("uuid", "Uuid") => Some("parse_uuid"),
        _ => None,
    }
}

/// The record conversion bound on a standard library function or method.
impl Direction {
    /// The name used in diagnostics for this conversion.
    pub fn format(self) -> &'static str {
        match self {
            Self::FromSqlite | Self::ToSqlite => "SQLite",
            Self::FromCsv | Self::ToCsv => "CSV",
            Self::FromJson | Self::ToJson => "JSON",
        }
    }

    /// Looks up the declared operation in the function's own file.
    pub fn declared(file: &str, class: Option<&str>, name: &str) -> Option<Self> {
        let module = file.strip_prefix("std/")?.strip_suffix(".crn")?;
        match class {
            Some(class) => conversion(&format!("{module}::{class}"), name),
            None => conversion(module, name),
        }
    }
}

/// The operation for a function declared by a standard library module.
pub fn conversion(module: &str, name: &str) -> Option<Direction> {
    match (module, name) {
        ("http", "get_json" | "_read_body")
        | ("http::Response", "json")
        | ("json", "parse_json") => Some(Direction::FromJson),
        ("http", "post_json") => Some(Direction::ToJson),
        ("json", "write_json" | "to_json") => Some(Direction::ToJson),
        ("sqlite::Database", "rows") => Some(Direction::FromSqlite),
        ("csv", "parse_csv") => Some(Direction::FromCsv),
        ("csv", "to_csv") => Some(Direction::ToCsv),
        _ => None,
    }
}
