//! Splitting a text from either side up to a maximum number of splits.

/// Splits `text` at `between` (or whitespace when `None`), at most `max` times.
pub fn split_n(
    text: &str,
    between: Option<&str>,
    max: i64,
    from_right: bool,
    line: u32,
) -> Vec<String> {
    let Some(sep) = between else {
        return split_space_n(text, max, from_right);
    };
    if sep.is_empty() {
        panic!("{FILE}:{line}: there is nothing to split at");
    }
    if max < 0 {
        return text.split(sep).map(String::from).collect();
    }

    let limit = (max as usize).saturating_add(1);
    if !from_right {
        return text.splitn(limit, sep).map(String::from).collect();
    }
    let mut out: Vec<String> = text.rsplitn(limit, sep).map(String::from).collect();
    out.reverse();
    out
}

/// Splits `text` on runs of whitespace from either side, at most `max` times.
fn split_space_n(text: &str, max: i64, from_right: bool) -> Vec<String> {
    if max < 0 {
        return words(text).into_iter().map(String::from).collect();
    }

    let is_space = |one: char| one.is_whitespace() || ('\x1c'..='\x1f').contains(&one);
    let mut out = Vec::new();
    let mut left = if from_right {
        text.trim_end_matches(is_space)
    } else {
        text.trim_start_matches(is_space)
    };

    for _ in 0..max {
        let found = if from_right { left.rfind(is_space) } else { left.find(is_space) };
        let Some(at) = found else { break };

        if from_right {
            let len = left[at..].chars().next().map_or(1, char::len_utf8);
            out.push(left[at + len..].to_owned());
            left = left[..at].trim_end_matches(is_space);
        } else {
            out.push(left[..at].to_owned());
            left = left[at..].trim_start_matches(is_space);
        }
    }

    if !left.is_empty() {
        out.push(left.to_owned());
    }
    if from_right {
        out.reverse();
    }
    out
}
