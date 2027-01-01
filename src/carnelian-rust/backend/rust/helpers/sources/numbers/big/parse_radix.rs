//! Unbounded integers with a base.

/// A signed integer in the requested or indicated base.
pub fn parse_radix(text: &str, base: i64) -> Result<carnelian_std::bigint::BigInt, ParseError> {
    let error = |message| ParseError { __prior: Vec::new(), message };
    carnelian_std::bigint::radix(strip(text), base)
        .ok_or_else(|| error(format!("{text:?} is no int in base {base}")))
}
