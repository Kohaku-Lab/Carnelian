//! Writing the helpers a file needs.

use std::collections::BTreeSet;

use crate::backend::rust::text::Rust;
use crate::lower::forms::Helper;

/// How a file calls a helper.
pub fn path(helper: Helper) -> &'static str {
    match helper {
        Helper::Exact => "crn::exact",
        Helper::Int => "crn::int",
        Helper::Item => "crn::item",
        Helper::Nothing => "crn::nothing",
        Helper::Order => "crn::order",
        Helper::ParseError => "crn::ParseError",
        Helper::ParseFloat => "crn::parse_float",
        Helper::ParseInt => "crn::parse_int",

        Helper::ReadText => "crn::read_text",
        Helper::Slice => "crn::slice",
        Helper::SortByKeys => "crn::sort_by_keys",
        Helper::Stop => "crn::stop",
        Helper::Strip => "crn::strip",
        Helper::Whole => "crn::whole",
        Helper::WriteText => "crn::write_text",
    }
}

/// The Rust of a helper, with `{FILE}` where the name of the `.crn` file belongs.
fn source(helper: Helper) -> &'static str {
    match helper {
        Helper::Exact => include_str!("sources/numbers/exact.rs"),
        Helper::Int => include_str!("sources/numbers/int.rs"),
        Helper::Item => include_str!("sources/lists/item.rs"),
        Helper::Nothing => include_str!("sources/stops/nothing.rs"),
        Helper::Order => include_str!("sources/lists/order.rs"),
        Helper::ParseError => include_str!("sources/texts/parse_error.rs"),
        Helper::ParseFloat => include_str!("sources/texts/parse_float.rs"),
        Helper::ParseInt => include_str!("sources/texts/parse_int.rs"),

        Helper::ReadText => include_str!("sources/files/read_text.rs"),
        Helper::Slice => include_str!("sources/lists/slice.rs"),
        Helper::SortByKeys => include_str!("sources/lists/sort_by_keys.rs"),
        Helper::Stop => include_str!("sources/stops/stop.rs"),
        Helper::Strip => include_str!("sources/texts/strip.rs"),
        Helper::Whole => include_str!("sources/numbers/whole.rs"),
        Helper::WriteText => include_str!("sources/files/write_text.rs"),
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
