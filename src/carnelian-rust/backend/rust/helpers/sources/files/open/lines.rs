//! The lines of an open file.

/// Each line that is left, with `\n` for its line end.
pub fn lines<F: std::io::BufRead>(
    file: &mut F,
) -> impl Iterator<Item = std::io::Result<String>> + '_ {
    let mut found = std::collections::VecDeque::new();
    std::iter::from_fn(move || {
        if found.is_empty() {
            let mut line = String::new();

            match file.read_line(&mut line) {
                Ok(0) => return None,
                Ok(_) if !line.as_bytes().contains(&b'\r') => return Some(Ok(line)),
                Ok(_) if trim_crlf(&mut line) => return Some(Ok(line)),
                Ok(_) => line = line.replace("\r\n", "\n").replace('\r', "\n"),
                Err(error) => return Some(Err(error)),
            }
            found.extend(line.split_inclusive('\n').map(String::from));
        }

        found.pop_front().map(Ok)
    })
}

/// Normalizes a single trailing `\r\n` in place when there is no earlier `\r`.
fn trim_crlf(line: &mut String) -> bool {
    if !line.ends_with("\r\n") || line.as_bytes()[..line.len() - 2].contains(&b'\r') {
        return false;
    }
    line.truncate(line.len() - 2);
    line.push('\n');
    true
}
