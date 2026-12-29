//! The library entry points that read and write typed records.

/// The conversion needed by a record function.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Direction {
    Read,
    Write,
}

/// The operation for a function declared by a standard library module.
pub fn conversion(module: &str, name: &str) -> Option<Direction> {
    match (module, name) {
        ("json", "parse_json") => Some(Direction::Read),
        ("json", "write_json" | "to_json") => Some(Direction::Write),
        _ => None,
    }
}
