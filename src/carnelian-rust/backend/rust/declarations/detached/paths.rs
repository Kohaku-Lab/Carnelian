//! Paths to other files, from a module inside of the one that they were written for.

/// The same Rust some modules further in: a path that begins with `super` goes up as many more.
pub fn deeper(rust: &str, modules: usize) -> String {
    local_paths(rust, modules, |_, _| false)
}

/// The local names of helper types in actual code and the paths that name other modules.
pub fn local_paths(
    rust: &str,
    modules: usize,
    mut shorten: impl FnMut(usize, &str) -> bool,
) -> String {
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

        if let Some(after) = rest.strip_prefix("crn::").filter(|_| !is_inside(&out)) {
            let name = after.split(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap_or("");
            if shorten(rust.len() - rest.len(), name) {
                rest = after;
                continue;
            }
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
    if rust.starts_with("/*") {
        return comment(rust);
    }

    if let Some(start) = rust.strip_prefix('r') {
        let hashes = start.len() - start.trim_start_matches('#').len();
        if let Some(raw) = start[hashes..].strip_prefix('"') {
            let end = format!("\"{}", &start[..hashes]);
            return raw.find(&end).map(|at| at + 3 + 2 * hashes);
        }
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

/// The end of a block comment, including any nested comments.
fn comment(rust: &str) -> Option<usize> {
    let mut depth = 1;
    let mut at = 2;
    while let Some(pair) = rust.as_bytes().get(at..at + 2) {
        match pair {
            b"*/" if depth == 1 => return Some(at + 2),
            b"*/" => depth -= 1,
            b"/*" => depth += 1,
            _ => {
                at += 1;
                continue;
            }
        }

        at += 2;
    }
    None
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
