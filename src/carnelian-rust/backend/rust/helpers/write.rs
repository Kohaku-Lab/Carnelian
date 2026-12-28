//! Writing the helpers a file needs.

use std::collections::BTreeSet;

use crate::backend::rust::text::Rust;
use crate::lower::forms::Helper;

/// How a file calls a helper.
pub fn path(helper: Helper) -> &'static str {
    match helper {
        Helper::Int => "crn::int",
        Helper::Item => "crn::item",
        Helper::Order => "crn::order",
        Helper::Slice => "crn::slice",
    }
}

/// The Rust of a helper, with `{FILE}` where the name of the `.crn` file belongs.
fn source(helper: Helper) -> &'static str {
    match helper {
        Helper::Int => include_str!("sources/int.rs"),
        Helper::Item => include_str!("sources/item.rs"),
        Helper::Order => include_str!("sources/order.rs"),
        Helper::Slice => include_str!("sources/slice.rs"),
    }
}

/// Writes the helpers a file needs. `name` is the `.crn` file that a stop names.
pub fn write(out: &mut Rust, needed: &BTreeSet<Helper>, name: &str) {
    if needed.is_empty() {
        return;
    }

    // The name stands inside a text that has braces of its own.
    let name = name.escape_debug().to_string().replace('{', "{{").replace('}', "}}");
    let sources: Vec<String> =
        needed.iter().map(|one| without_head(source(*one)).replace("{FILE}", &name)).collect();

    out.line(0, "\nmod crn {", None);
    out.line(1, sources.join("\n").trim_end(), None);
    out.line(0, "}", None);
}

/// The Rust of a helper without the line that says what the file is for.
fn without_head(source: &str) -> String {
    source.lines().skip(2).map(|line| format!("{line}\n")).collect()
}
