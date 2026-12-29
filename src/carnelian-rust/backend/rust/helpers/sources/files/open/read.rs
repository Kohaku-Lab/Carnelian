//! The text of an open file.

/// What is left to read, with `\n` for every line end.
pub fn read(file: &mut impl std::io::Read) -> std::io::Result<String> {
    let text = std::io::read_to_string(file)?;
    Ok(text.replace("\r\n", "\n").replace('\r', "\n"))
}
