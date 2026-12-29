//! Lines of Rust. Nothing in them changes but how far from the left edge all of them stand.

use crate::syntax::lexer::Texts;

/// The lines, of which the first ones begin `depth` steps from the left edge. A line that begins inside of a text
/// of Rust stays as it is.
pub fn indented(lines: &str, depth: usize) -> String {
    let space = "    ".repeat(depth);
    let mut texts = Texts::new();
    let mut read: Vec<(bool, &str)> = Vec::new();
    for line in lines.lines() {
        read.push((texts.is_open(), line));
        texts.pass(&format!("{line}\n"));
    }

    let code = read.iter().filter(|(is_text, line)| !is_text && !line.trim().is_empty());
    let margin = code.map(|(_, line)| line.len() - line.trim_start().len()).min().unwrap_or(0);
    let lines = read.into_iter().map(|(is_text, line)| match is_text {
        true => format!("{line}\n"),
        false if line.trim().is_empty() => "\n".to_owned(),
        false => format!("{space}{}\n", &line[margin..]),
    });
    lines.collect()
}
