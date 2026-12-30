//! Files that are read.

/// The text of a file, with `\n` for every line end.
pub fn read_text(path: &str) -> std::io::Result<String> {
    let text = std::fs::read_to_string(path)?;
    let bytes = text.as_bytes();
    if !bytes.contains(&b'\r') {
        return Ok(text);
    }

    let (mut out, mut at) = (String::with_capacity(text.len()), 0);
    while let Some(step) = bytes[at..].iter().position(|&b| b == b'\r') {
        let hit = at + step;
        out.push_str(&text[at..hit]);
        out.push('\n');
        at = hit + 1 + usize::from(bytes.get(hit + 1) == Some(&b'\n'));
    }
    out.push_str(&text[at..]);
    Ok(out)
}
