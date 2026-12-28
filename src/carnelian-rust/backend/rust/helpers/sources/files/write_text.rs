//! Files that are written.

/// Writes a file, which has only this text then.
pub fn write_text(path: &str, text: &str) -> std::io::Result<()> {
    std::fs::write(path, text)
}
