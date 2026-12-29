//! What `build.rs` and `Cargo.toml` say about Carnelian, and both without it.

/// The call in a `build.rs`, up to its argument.
const CALL: &str = "carnelian::build(";

/// The source folder and the rest of the build script, without the call.
pub fn build_script(script: &str) -> Option<(&str, Option<String>)> {
    let (before, rest) = script.split_once(CALL)?;
    let line = before.rsplit('\n').next()?.trim();
    if rest.contains(CALL) || (!line.is_empty() && !line.ends_with(['{', ';', '}'])) {
        return None;
    }

    let (folder, rest) = rest.trim_start().strip_prefix('"')?.split_once('"')?;
    let rest = rest.trim_start().strip_prefix(')')?;
    let after = match rest.trim_start().strip_prefix(';') {
        Some(after) => after,
        None if rest.trim_start().starts_with('}') => rest,
        None => return None,
    };
    Some((folder, without_call(before, after)))
}

/// A `build.rs` without the call. Nothing when it did nothing else.
fn without_call(before: &str, after: &str) -> Option<String> {
    let start = before.trim_end_matches([' ', '\t']);
    let end = after.trim_start_matches([' ', '\t']);
    let text = match (start.ends_with('\n'), end.split_once('\n')) {
        (true, Some(("" | "\r", tail))) => format!("{start}{tail}"),
        _ => format!("{before}{end}"),
    };

    let is_said = |line: &&str| !line.trim().is_empty() && !line.trim_start().starts_with("//");
    let rest: String = text.lines().filter(is_said).flat_map(str::split_whitespace).collect();
    (rest != "fnmain(){}").then_some(text)
}

/// A `Cargo.toml` without Carnelian among what its `build.rs` needs. Nothing when it is not there.
pub fn without_carnelian(manifest: &str) -> Option<String> {
    let mut parts: Vec<Vec<&str>> = vec![Vec::new()];
    for line in manifest.lines() {
        if line.starts_with('[') {
            parts.push(Vec::new());
        }
        parts.last_mut()?.push(line);
    }

    // Its line in the table, or the table that it has alone.
    let is_its = |line: &&str| {
        let rest = line.strip_prefix("carnelian");
        rest.is_some_and(|rest| rest.starts_with([' ', '=', '.']))
    };
    let mut is_found = false;
    for part in &mut parts {
        let head = part.first().copied().unwrap_or("").trim_end();
        if head == "[build-dependencies.carnelian]" {
            is_found = true;
            part.clear();
        }

        if head == "[build-dependencies]" && part.iter().any(is_its) {
            is_found = true;
            part.retain(|line| !is_its(line));
            if part.iter().skip(1).all(|line| line.trim().is_empty()) {
                part.clear();
            }
        }
    }

    let text = parts.concat().join("\n");
    is_found.then(|| format!("{}\n", text.trim_end()))
}
