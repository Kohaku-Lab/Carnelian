//! How one class is a kind of those above it, and of itself.

use crate::backend::rust::declarations::classes::family::methods::{blocks, listed};
use crate::backend::rust::text::Rust;
use crate::form::rust::{Family, Struct};

/// Says of which open classes the objects of this one are a kind, the nearest first.
pub fn member(out: &mut Rust, one: &Struct, copies_deeply: bool) {
    if one.families.is_empty() {
        return;
    }

    let origin = Some(one.span);
    let name = match one.written == one.data {
        true => String::new(),
        false => format!(" as {:?}", one.written),
    };
    let answers = answers(one, copies_deeply);
    let answers =
        if answers.is_empty() { answers } else { format!(": {}", answers.trim_end_matches(", ")) };
    let own = if one.is_open { format!(", {}", one.name) } else { String::new() };
    let first = format!("{} of {}{own}{name}{answers};", one.exact, one.data);

    if one.families.iter().all(|family| family.path.is_empty()) {
        return out.line(0, &format!("\ncarnelian_std::kind! {{ {first} }}"), origin);
    }
    out.line(0, "\ncarnelian_std::kind! {", origin);
    out.line(1, &first, origin);

    for family in one.families.iter().filter(|family| !family.path.is_empty()) {
        let head = format!("in {} = {}{}", family.handle, family.kind, part(one, family));
        listed(out, &head, &blocks(one, family), origin);
    }
    out.line(0, "}", origin);
}

/// Where the part of the class above is in the object.
fn part(one: &Struct, family: &Family) -> String {
    let from = if one.is_open { format!(", from {}", one.name) } else { String::new() };
    format!(" as {}, by {}{from}", family.data, family.path)
}

/// What the object itself answers to what somebody asks of it, each with a comma behind it.
fn answers(one: &Struct, copies_deeply: bool) -> String {
    let mut words = Vec::new();
    if one.is_shown {
        words.push(if one.abilities.says_repr { "says" } else { "shown" }.to_owned());
    }

    if one.abilities.says_equal {
        let above = one.abilities.compared_as.iter().find(|(name, _)| *name == "equals");
        words.push(format!("equal_to({})", above.map_or(&one.name, |(_, handle)| handle)));
    } else if one.auto_eq {
        words.push("equal".to_owned());
    }
    if copies_deeply {
        words.push("copied".to_owned());
    }

    if one.record.to_json && one.families.iter().any(|family| family.to_json) {
        words.push("json".to_owned());
    }
    if one.record.to_csv && one.families.iter().any(|family| family.to_csv) {
        words.push("row".to_owned());
    }

    let links = one.families.iter().flat_map(|family| {
        let way = if family.path.is_empty() { String::new() } else { format!("{}.", family.path) };
        family.links.iter().map(move |field| format!("{way}{field}"))
    });
    let links: Vec<_> = links.collect();
    if !links.is_empty() {
        words.push(format!("links({})", links.join(", ")));
    }
    words.iter().map(|word| format!("{word}, ")).collect()
}
