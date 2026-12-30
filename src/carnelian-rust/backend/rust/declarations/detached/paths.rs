//! Paths to other files, from a module inside of the one that they were written for.

/// The same Rust some modules further in: a path that begins with `super` goes up as many more.
pub fn deeper(rust: &str, modules: usize) -> String {
    let more = "super::".repeat(modules);
    let mut out = String::with_capacity(rust.len());
    let mut rest = rust;

    while !rest.is_empty() {
        if rest.starts_with("super::") && !is_inside(&out) {
            out += &more;
            // The others of the same path stand behind this one, and stay.
            let path = rest.len() - rest.trim_start_matches("super::").len();
            out += &rest[..path];
            rest = &rest[path..];
            continue;
        }

        let whole = literal(rest).unwrap_or_else(|| rest.chars().next().map_or(0, char::len_utf8));
        out += &rest[..whole];
        rest = &rest[whole..];
    }
    out
}

/// Whether what comes next goes on with a name or a path.
fn is_inside(before: &str) -> bool {
    before.ends_with(|c: char| c.is_alphanumeric() || c == '_' || c == ':')
}

/// How long the text, the character or the comment is that begins here, if one does.
fn literal(rust: &str) -> Option<usize> {
    if rust.starts_with("//") {
        return Some(rust.find('\n').unwrap_or(rust.len()));
    }
    if let Some(inside) = rust.strip_prefix('"') {
        return Some(1 + closed(inside, '"')?);
    }

    // A lifetime has no second quote right behind it.
    let inside = rust.strip_prefix('\'')?;
    let end = closed(inside, '\'')?;
    let is_one = inside.starts_with('\\') || inside.chars().nth(1) == Some('\'');
    is_one.then_some(1 + end)
}

/// Where something in quotes is over, behind the last quote.
fn closed(inside: &str, quote: char) -> Option<usize> {
    let mut is_escaped = false;
    for (at, c) in inside.char_indices() {
        match c {
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            _ if c == quote => return Some(at + c.len_utf8()),
            _ => {}
        }
    }
    None
}
