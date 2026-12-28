//! Bools as text.

/// A bool as it is written in a program.
pub fn bool_text(value: bool) -> &'static str {
    if value { "True" } else { "False" }
}
