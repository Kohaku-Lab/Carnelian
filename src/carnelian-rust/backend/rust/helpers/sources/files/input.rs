//! Reading one line of standard input.

/// Writes the prompt and reads a line, raising an I/O error at end of input.
pub fn input(prompt: impl std::fmt::Display) -> std::io::Result<String> {
    use std::io::Write;

    let mut out = std::io::stdout();
    write!(out, "{prompt}")?;
    out.flush()?;

    let mut line = String::new();
    if std::io::stdin().read_line(&mut line)? == 0 {
        return Err(std::io::Error::new(std::io::ErrorKind::UnexpectedEof, "end of input"));
    }
    if line.ends_with('\n') {
        line.pop();
        if line.ends_with('\r') {
            line.pop();
        }
    }
    Ok(line)
}
