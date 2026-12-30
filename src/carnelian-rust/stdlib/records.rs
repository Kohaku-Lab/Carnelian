//! The library entry points that read and write typed records.

/// The conversion needed by a record function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    FromJson,
    ToJson,
    FromCsv,
    ToCsv,
}

/// The operation for a function declared by a standard library module.
pub fn conversion(module: &str, name: &str) -> Option<Direction> {
    match (module, name) {
        ("http", "get_json") | ("http::Response", "json") | ("json", "parse_json") => {
            Some(Direction::FromJson)
        }
        ("http", "post_json") => Some(Direction::ToJson),
        ("json", "write_json" | "to_json") => Some(Direction::ToJson),
        ("csv", "parse_csv") => Some(Direction::FromCsv),
        ("csv", "to_csv") => Some(Direction::ToCsv),
        _ => None,
    }
}
