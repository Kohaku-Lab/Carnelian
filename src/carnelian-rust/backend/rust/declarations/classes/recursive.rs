//! Destruction and equality along links to another object of the same class.

use crate::backend::rust::text::Rust;
use crate::form::rust::Struct;

/// Writes the operations on recursive data that need an explicit work list.
pub fn impls(out: &mut Rust, one: &Struct) {
    if one.links.is_empty() {
        return;
    }
    drop_data(out, one);
    if one.auto_eq {
        compare(out, one);
    }
}

/// Releases a chain or a tree, stopping at each child that still has another owner.
fn drop_data(out: &mut Rust, one: &Struct) {
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    let take = if one.owns_parts { "crn::own::alone" } else { "crn::alone" };
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));

    line(0, &format!("\nimpl{holds} Drop for {}{args} {{", one.data));
    line(1, "fn drop(&mut self) {");

    if let ([field], false) = (one.links.as_slice(), one.is_open) {
        line(2, &format!("let mut next = self.{field}.take();"));
        line(2, "while let Some(child) = next {");
        line(3, &format!("next = {take}(child.0).and_then(|mut data| data.{field}.take());"));
        line(2, "}");
    } else {
        line(2, "let mut work = Vec::new();");
        for field in &one.links {
            line(2, &format!("work.extend(self.{field}.take());"));
        }

        release(out, one, take);
    }
    out.line(0, "    }\n}", Some(one.span));
}

/// Goes on with what each of them leads to, unless somebody else still has it.
fn release(out: &mut Rust, one: &Struct, take: &str) {
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(2, "while let Some(child) = work.pop() {");

    if one.is_open {
        let counted = "carnelian_std::own::kin::Handle::into_counted(child.0)";
        let level = one.families.len();
        line(3, &format!("{counted}.__crn_links_{level}(&mut work);"));
    } else {
        line(3, &format!("if let Some(mut data) = {take}(child.0) {{"));
        for field in &one.links {
            line(4, &format!("work.extend(data.{field}.take());"));
        }
        line(3, "}");
    }
    line(2, "}");
}

/// Compares corresponding nodes, visiting each pair once even in a graph with a cycle.
fn compare(out: &mut Rust, one: &Struct) {
    let generics = one.abilities.generics.replace(": Clone", ": PartialEq");
    let args = &one.abilities.args;
    let place = match (one.is_open, one.owns_parts) {
        (true, _) => "carnelian_std::own::kin::Handle::place",
        (_, true) => "crn::own::place",
        (_, false) => "crn::place",
    };

    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl{generics} PartialEq for {}{args} {{", one.data));
    line(1, "fn eq(&self, other: &Self) -> bool {");
    line(2, "let mut work = Vec::new();");
    line(2, "let mut seen = std::collections::HashSet::new();");
    line(2, "let mut compare = |x: &Self, y: &Self, work: &mut Vec<_>| {");

    for field in &one.fields {
        let f = &field.path;
        if one.links.contains(f) {
            line(3, &format!("match (&x.{f}, &y.{f}) {{"));
            line(4, "(Some(a), Some(b)) => {");
            line(5, &format!("if seen.insert(({place}(&a.0), {place}(&b.0))) {{"));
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
        line(3, &format!("match (a.__crn_kind::<{exact}>(), b.__crn_kind::<{exact}>()) {{"));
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
