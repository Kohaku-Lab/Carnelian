//! What `build.rs` and `Cargo.toml` say about Carnelian, and both without it.

/// The call in a `build.rs`, up to its argument.
const CALL: &str = "carnelian::build(";

/// The folder that a `build.rs` turns into Rust, when it says so once and as a text.
pub fn called_folder(script: &str) -> Option<&str> {
    let (_, rest) = script.split_once(CALL)?;
    let (folder, rest) = rest.trim_start().strip_prefix('"')?.split_once('"')?;
    (!rest.contains(CALL) && rest.trim_start().starts_with(')')).then_some(folder)
}

/// A `build.rs` without the call. Nothing when it did nothing else.
pub fn without_call(script: &str) -> Option<String> {
    let lines = script.lines().filter(|line| !line.contains(CALL));
    let text: String = lines.map(|line| format!("{line}\n")).collect();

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
