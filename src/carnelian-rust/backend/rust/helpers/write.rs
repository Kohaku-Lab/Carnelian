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

/// Writes the helpers a file needs. `name` is the `.crn` file that a stop names.
pub fn write(out: &mut Rust, needed: &BTreeSet<Helper>, name: &str) {
    if needed.is_empty() {
        return;
    }

    // The name stands inside a text that has braces of its own.
    let name = name.escape_debug().to_string().replace('{', "{{").replace('}', "}}");
    let sources = needed.iter().map(|helper| {
        let (_, _, source) = row(*helper);
        without_head(source).replace("{FILE}", &name)
    });
    let sources: Vec<String> = sources.collect();

    out.line(0, "\nmod crn {", None);
    out.line(1, sources.join("\n").trim_end(), None);
    out.line(0, "}", None);
}

/// The Rust of a helper without the line that says what the file is for.
fn without_head(source: &str) -> String {
    source.lines().skip(2).map(|line| format!("{line}\n")).collect()
}
