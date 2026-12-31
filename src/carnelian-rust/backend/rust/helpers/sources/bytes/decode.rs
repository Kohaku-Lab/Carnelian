//! Texts in bytes.

/// The text that these bytes are in UTF-8.
pub fn decode(bytes: &[u8]) -> Result<String, ParseError> {
    match std::str::from_utf8(bytes) {
        Ok(text) => Ok(text.to_owned()),
        Err(why) => Err(ParseError { __prior: Vec::new(), message: format!("these bytes are no text: {why}") }),
    }
}
