//! Text for an open file.

/// Writes all of a text.
pub fn write(file: &mut impl std::io::Write, text: &str) -> std::io::Result<()> {
    file.write_all(text.as_bytes())
}
