//! One name for things that are not there at the same time.

use std::collections::HashSet;

use crate::form::rust::Stmt;
use crate::form::tidy::going::times;
use crate::form::tidy::names::binding::{each_name, Given};
use crate::types::rust::{choose, RustKind};

/// Lets lines call things what the program calls them, where nobody asks for another thing of that name any
/// more. `item_` is `item` then, from its line to the end of its block.
pub fn same_names(lines: &mut [Stmt]) {
    each_name(lines, &mut |given, scope| shorter(given, scope));
}

/// A name with fewer lines behind it that none of these lines say. One with a capital letter may be a constant.
fn shorter(given: &Given, lines: &[Stmt]) -> Option<String> {
    let name = given.name;
    let base = name.trim_end_matches('_');
    if base == "self" || !base.starts_with(|one: char| one.is_lowercase()) {
        return None;
    }

    // A word of Rust keeps what makes it a name.
    let is_free = |short: &String| {
        choose(short, RustKind::Local, &HashSet::new()) == *short
            && !given.beside.contains(short)
            && times(lines, short) == 0
    };
    (base.len()..name.len()).map(|end| name[..end].to_owned()).find(is_free)
}
