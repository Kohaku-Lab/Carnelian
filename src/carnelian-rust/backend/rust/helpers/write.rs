//! Writing the helpers a file needs.

use std::collections::BTreeSet;

use crate::backend::rust::helpers::table::row;
use crate::backend::rust::text::Rust;
use crate::lower::forms::Helper;

/// How a file calls a helper.
pub fn path(helper: Helper) -> String {
    let (_, name, _) = row(helper);
    format!("crn::{name}")
}

/// Writes the helpers a file needs. `name` is the `.crn` file that a stop names. Without one it names the
/// line of the Rust that called the helper.
pub fn write(out: &mut Rust, needed: &BTreeSet<Helper>, name: Option<&str>, for_tests: bool) {
    if needed.is_empty() {
        return;
    }

    // The name stands inside a text that has braces of its own.
    let name =
        name.map(|name| name.escape_debug().to_string().replace('{', "{{").replace('}', "}}"));
    let sources = needed.iter().map(|helper| {
        let (_, _, source) = row(*helper);
        let source = without_head(source);
        match &name {
            Some(name) => source.replace("{FILE}", name),
            None => without_line(&source),
        }
    });
    let sources: Vec<String> = sources.collect();

    // What only a test calls is not there otherwise.
    let mark = if for_tests { "#[allow(dead_code)]\n" } else { "" };
    out.line(0, &format!("\n{mark}mod crn {{"), None);
    out.line(1, sources.join("\n").trim_end(), None);
    out.line(0, "}", None);
}

/// The Rust of a helper without the line that says what the file is for.
fn without_head(source: &str) -> String {
    source.lines().skip(2).map(|line| format!("{line}\n")).collect()
}

/// The Rust of a helper that gets no number of a line. Rust itself tells where it was called.
fn without_line(source: &str) -> String {
    if !source.contains("line: u32") {
        return source.to_owned();
    }

    // The mark stands above each function that got the number.
    let mut out = String::new();
    let functions = source.split_inclusive("pub fn ").collect::<Vec<_>>();
    for (at, part) in functions.iter().enumerate() {
        let next = functions.get(at + 1).and_then(|next| next.split('{').next());
        let is_marked = next.is_some_and(|head| head.contains("line: u32"));

        match part.strip_suffix("pub fn ").filter(|_| is_marked) {
            Some(before) => {
                let space = &before[before.rfind('\n').map_or(0, |end| end + 1)..];
                out += &format!("{before}#[track_caller]\n{space}pub fn ");
            }
            None => out += part,
        }
    }

    let gone = ["    line: u32,\n", ", line: u32", "line: u32", "{FILE}:{line}: "];
    let out = gone.iter().fold(out, |out, gone| out.replace(gone, ""));
    out.replace("fn at(self)", "fn value(self)")
}
