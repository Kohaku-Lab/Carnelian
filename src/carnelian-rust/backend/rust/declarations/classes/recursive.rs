//! Destruction along links to another object of the same class, and every equality that Rust does not derive.

use crate::backend::rust::text::Rust;
use crate::form::rust::Struct;
use crate::layout::implementing;

/// Writes the operations on recursive data that need an explicit work list.
pub fn impls(out: &mut Rust, one: &Struct) {
    if !one.links.is_empty() {
        drop_data(out, one);
    }
    match compares(one) {
        true if one.links.is_empty() => by_fields(out, one),
        true => compare(out, one),
        false => (),
    }
}

/// Whether the comparison of two objects is written here.
pub fn compares(one: &Struct) -> bool {
    one.auto_eq && (!one.links.is_empty() || one.abilities.equal_bounds.is_some())
}

/// The first lines of a comparison.
fn head(out: &mut Rust, one: &Struct) {
    let derived = || one.abilities.generics.replace(": Clone", ": PartialEq");
    let generics = one.abilities.equal_bounds.clone().unwrap_or_else(derived);
    let args = &one.abilities.args;

    let of = format!("PartialEq for {}{args} {{", one.data);
    out.line(0, &format!("\n{}", implementing(&generics, &of)), Some(one.span));
    out.line(1, "fn eq(&self, other: &Self) -> bool {", Some(one.span));
}

/// Compares one field after the other.
fn by_fields(out: &mut Rust, one: &Struct) {
    head(out, one);
    let fields = one.fields.iter().map(|field| format!("self.{0} == other.{0}", field.path));
    let all = fields.collect::<Vec<_>>().join(" && ");
    out.line(2, &all, Some(one.span));
    out.line(0, "    }\n}", Some(one.span));
}

/// Releases a chain or a tree, stopping at each child that still has another owner.
fn drop_data(out: &mut Rust, one: &Struct) {
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let take = if one.owns_parts { "crn::own::alone" } else { "crn::alone" };
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));

    let of = format!("Drop for {}{args} {{", one.data);
    line(0, &format!("\n{}", implementing(holds, &of)));
    line(1, "fn drop(&mut self) {");

    if one.is_open {
        let links = one.links.iter().map(|field| format!("self.{field}.take()"));
        let links = links.collect::<Vec<_>>().join(", ");
        line(2, &format!("crn::kin::release([{links}]);"));
    } else if let [field] = one.links.as_slice() {
        line(2, &format!("let mut next = self.{field}.take();"));

        line(2, "while let Some(child) = next {");
        line(3, &format!("next = {take}(child.0).and_then(|mut data| data.{field}.take());"));
        line(2, "}");
    } else {
        line(2, "let mut work = Vec::new();");
        for field in &one.links {
            line(2, &format!("work.extend(self.{field}.take());"));
        }

        line(2, "while let Some(child) = work.pop() {");
        line(3, &format!("if let Some(mut data) = {take}(child.0) {{"));

        for field in &one.links {
            line(4, &format!("work.extend(data.{field}.take());"));
        }
        line(3, "}");
        line(2, "}");
    }
    out.line(0, "    }\n}", Some(one.span));
}

/// Compares corresponding nodes, visiting each pair once even in a graph with a cycle.
fn compare(out: &mut Rust, one: &Struct) {
    head(out, one);
    let place = match (one.is_open, one.owns_parts) {
        (true, _) => "crn::kin::place",
        (_, true) => "crn::own::place",
        (_, false) => "crn::place",
    };

    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(2, "let mut work = Vec::new();");
    line(2, "let mut seen = std::collections::HashSet::new();");
    line(2, "let mut compare = |x: &Self, y: &Self, work: &mut Vec<_>| {");

    for field in &one.fields {
        let f = &field.path;
        if one.links.contains(f) {
            line(3, &format!("match (&x.{f}, &y.{f}) {{"));
            line(4, "(Some(a), Some(b)) => {");
            let inner = if one.is_open { "" } else { ".0" };
            let by = if one.is_open { "" } else { "&" };
            line(5, &format!("if seen.insert(({place}({by}a{inner}), {place}({by}b{inner}))) {{"));
            match one.is_open {
                true => line(6, "work.push((a.clone(), b.clone()));"),
                false => line(6, "work.push((a.0.clone(), b.0.clone()));"),
            }

            line(5, "}");
            line(4, "}");
            line(4, "(None, None) => (),");
            line(4, "_ => return false,");
            line(3, "}");
        } else {
            line(3, &format!("if x.{f} != y.{f} {{ return false; }}"));
        }
    }
    line(3, "true");
    line(2, "};");
    walk(out, one);
}

/// Goes on with the pairs that were found, until one differs.
fn walk(out: &mut Rust, one: &Struct) {
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(2, "if !compare(self, other, &mut work) { return false; }");
    line(2, "while let Some((a, b)) = work.pop() {");

    if one.is_open {
        let exact = &one.exact;
        line(3, &format!("match (crn::kin::of::<{exact}>(&a), crn::kin::of::<{exact}>(&b)) {{"));
        line(4, "(Some(a), Some(b)) => {");
        line(5, "if !compare(&a.borrow(), &b.borrow(), &mut work) { return false; }");
        line(4, "}");
        line(4, "_ => if a != b { return false; },");
        line(3, "}");
    } else {
        line(3, "if !compare(&a.borrow(), &b.borrow(), &mut work) { return false; }");
    }

    line(2, "}");
    line(2, "true");
    line(1, "}");
    line(0, "}");
}
