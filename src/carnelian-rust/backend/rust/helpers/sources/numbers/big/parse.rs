//! Arbitrary-size integers in text.

/// The decimal integer in a text, or a parse error.
pub fn parse_bigint(text: &str) -> Result<carnelian_std::bigint::BigInt, ParseError> {
    carnelian_std::bigint::parse(strip(text))
        .ok_or_else(|| ParseError { __prior: Vec::new(), message: format!("{text:?} is no bigint") })
}
