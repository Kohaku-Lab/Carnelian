//! Files that are read.

/// The text of a file, with `\n` for every line end.
pub fn read_text(path: &str) -> std::io::Result<String> {
    let text = std::fs::read_to_string(path)?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}
