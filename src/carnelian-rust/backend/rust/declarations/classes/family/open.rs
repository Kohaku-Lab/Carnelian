//! What every kind of a class does, and the handle that may lead to any of them.

use crate::backend::rust::declarations::classes::family::methods::{
    asked, blocks, from_above, listed,
};
use crate::backend::rust::text::Rust;
use crate::form::rust::Struct;

/// Writes the handle of a class with others below it, which asks an object for what its class does.
pub fn open(out: &mut Rust, one: &Struct) {
    let Some(family) = one.families.first().filter(|_| one.is_open) else { return };
    let origin = Some(one.span);
    out.line(0, "\ncarnelian_std::family! {", origin);

    let word = if one.public { "pub " } else { "pub(crate) " };
    let mut head =
        format!("{word}{} = {} of {}, {}", family.handle, family.kind, family.data, one.exact);
    if let Some(above) = one.families.get(1) {
        head += &format!(", in {}", above.kind);
    }
    if family.crosses {
        head += ", in crn::Crosses";
    }

    let words = [
        (family.crosses, "crosses"),
        (one.record.to_csv, "row"),
        (one.abilities.says_equal && family.compares_anywhere, "equal_anywhere"),
        (!one.abilities.says_equal && one.auto_eq, "equal"),
    ];
    let words = words.into_iter().filter_map(|(is_so, word)| is_so.then_some(word));
    let words: Vec<_> = words.collect();
    if !words.is_empty() {
        head += &format!(": {}", words.join(", "));
    }

    let mut all = blocks(one, family);
    all.extend(asked(one));
    listed(out, &head, &all, origin);
    out.line(0, "}", origin);
    from_above(out, one);
}
