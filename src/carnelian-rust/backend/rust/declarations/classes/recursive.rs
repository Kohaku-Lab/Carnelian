//! Destruction, deep copies and equality along links to another object of the same class.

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

    if let [field] = one.links.as_slice() {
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
    line(1, "}");
    line(0, "}");
}

/// Compares corresponding nodes, visiting each pair once even in a graph with a cycle.
fn compare(out: &mut Rust, one: &Struct) {
    let generics = one.abilities.generics.replace(": Clone", ": PartialEq");
    let args = &one.abilities.args;
    let place = if one.owns_parts { "crn::own::place" } else { "crn::place" };
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl{generics} PartialEq for {}{args} {{", one.data));
    line(1, "fn eq(&self, other: &Self) -> bool {");
    line(2, "let mut work = Vec::new();");
    line(2, "let mut seen = std::collections::HashSet::new();");
    line(2, "let mut compare = |x: &Self, y: &Self, work: &mut Vec<_>| {");

    for field in &one.fields {
        let f = &field.name;
        if one.links.contains(f) {
            line(3, &format!("match (&x.{f}, &y.{f}) {{"));
            line(4, "(Some(a), Some(b)) => {");
            line(5, &format!("if seen.insert(({place}(&a.0), {place}(&b.0))) {{"));
            line(6, "work.push((a.0.clone(), b.0.clone()));");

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

    line(2, "if !compare(self, other, &mut work) { return false; }");
    line(2, "while let Some((a, b)) = work.pop() {");
    line(3, "if !compare(&a.borrow(), &b.borrow(), &mut work) { return false; }");
    line(2, "}");
    line(2, "true");
    line(1, "}");
    line(0, "}");
}

/// Copies all reachable children and connects the new nodes to one another.
pub fn copy(out: &mut Rust, one: &Struct, generics: &str) {
    let handle = format!("{}{}", one.name, one.abilities.args);
    let place = if one.owns_parts { "crn::own::place" } else { "crn::place" };
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));

    let data = format!("{}{}", one.data, one.abilities.args);
    line(0, &format!("\nimpl{generics} {data} {{"));
    line(1, &format!("fn __crn_copy(&self, source: Option<&{handle}>) -> {handle} {{"));
    let fields = one.fields.iter().map(|field| {
        let f = &field.name;
        match one.links.contains(f) {
            true => format!("{f}: None"),
            false => format!("{f}: carnelian_std::Apart::apart(&_source.{f})"),
        }
    });
    let fields = fields.collect::<Vec<_>>().join(", ");
    line(2, &format!("let node = |_source: &Self| Self {{ {fields} }};"));

    line(2, &format!("let root = {}::from(node(self));", one.name));
    line(2, "let mut copies = std::collections::HashMap::new();");
    line(2, "if let Some(source) = source {");
    line(3, &format!("copies.insert({place}(source), root.clone());"));
    line(2, "}");
    line(2, "let mut work = Vec::new();");

    line(2, &format!("let mut link = |child: &{handle}, work: &mut Vec<_>| {{"));
    line(3, &format!("copies.entry({place}(child)).or_insert_with(|| {{"));
    line(4, &format!("let copy = {}::from(node(&child.borrow()));", one.name));
    line(4, "work.push((child.clone(), copy.clone()));");
    line(4, "copy");
    line(3, "}).clone()");
    line(2, "};");

    let child = "map(|child| link(child, &mut work))";
    for f in &one.links {
        line(2, &format!("root.borrow_mut().{f} = self.{f}.as_ref().{child};"));
    }

    line(2, "while let Some((source, copy)) = work.pop() {");
    line(3, "let source = source.borrow();");
    line(3, "let mut copy = copy.borrow_mut();");
    for f in &one.links {
        line(3, &format!("copy.{f} = source.{f}.as_ref().{child};"));
    }
    line(2, "}");
    line(2, "root");
    line(1, "}");
    line(0, "}");
}
