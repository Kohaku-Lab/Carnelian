//! Parsing a float in a project that uses single precision.

/// Check the same spelling as for a double, then round directly from decimal digits.
pub fn parse_single(text: &str) -> Result<f32, ParseError> {
    let wide = parse_float(text)?;
    let word = strip(text);
    let n = if word.contains('_') { word.replace('_', "").parse() } else { word.parse() };
    let n: f32 = n.expect("a checked decimal spelling");
    if wide.is_finite() && !n.is_finite() {
        return Err(ParseError { __prior: Vec::new(), message: format!("{text:?} does not fit into f32") });
    }
    Ok(n)
}
