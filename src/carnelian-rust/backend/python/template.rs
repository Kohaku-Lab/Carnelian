//! Rust that stands in a file of its own, with places to fill in.

/// The Rust of a source without the line that says what the file is for.
pub fn body(source: &str) -> &str {
    source.split_once("\n\n").map_or(source, |(_, body)| body).trim_end()
}

/// The same with a text in the place of each `{NAME}`.
pub fn filled(source: &str, places: &[(&str, &str)]) -> String {
    let mut text = body(source).to_owned();
    for (name, value) in places {
        text = text.replace(&format!("{{{name}}}"), value);
    }
    text
}

/// A text of several lines, each of which stands `deep` steps from the left edge.
pub fn deeper(text: &str, deep: usize) -> String {
    let space = "    ".repeat(deep);
    let lines = text.lines().map(|line| match line.is_empty() {
        true => String::new(),
        false => format!("{space}{line}"),
    });
    lines.collect::<Vec<String>>().join("\n")
}
