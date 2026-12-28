//! The functions the compiler adds to a file. They stand in a module `crn` at its end.

use std::collections::BTreeSet;

use crate::backend::rust::text::Rust;
use crate::lower::forms::Helper;

/// The Rust of `Helper::Fits`.
const FITS: &str = "\
/// The number, or a stop that names the line where it does not fit.
pub fn fits(number: Option<i64>, line: u32) -> i64 {
    match number {
        Some(number) => number,
        None => panic!(\"{FILE}:{line}: the result does not fit into int\"),
    }
}";

/// How a file calls a helper.
pub fn path(helper: Helper) -> &'static str {
    match helper {
        Helper::Fits => "crn::fits",
    }
}

/// Writes the helpers a file needs. `name` is the `.crn` file that a stop names.
pub fn helpers(out: &mut Rust, needed: &BTreeSet<Helper>, name: &str) {
    if needed.is_empty() {
        return;
    }

    out.line(0, "", None);
    out.line(0, "mod crn {", None);
    for (at, helper) in needed.iter().enumerate() {
        if at > 0 {
            out.line(0, "", None);
        }
        for line in source(*helper).replace("{FILE}", name).lines() {
            out.line(1, line, None);
        }
    }
    out.line(0, "}", None);
}

/// The Rust of a helper, with `{FILE}` where the name of the `.crn` file belongs.
fn source(helper: Helper) -> &'static str {
    match helper {
        Helper::Fits => FITS,
    }
}
