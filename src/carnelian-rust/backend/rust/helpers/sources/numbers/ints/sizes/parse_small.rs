//! Parsing an integer in a project that uses signed 32-bit integers.

/// The parsed value or a parse error, including a width overflow.
pub fn parse_small(value: Result<i64, ParseError>) -> Result<i32, ParseError> {
    let n = value?;
    let error = |message| ParseError { __prior: Vec::new(), message };
    i32::try_from(n).map_err(|_| error(format!("{n} does not fit into i32")))
}
