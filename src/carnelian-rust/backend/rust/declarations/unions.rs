//! A union, conversions from its members and the text of each value.

use crate::backend::rust::text::Rust;
use crate::form::rust::{Enum, Union};
use crate::layout::is_lower_type;

/// Defines the union once and exposes it under each name used here.
pub fn write(out: &mut Rust, one: &Enum, union: &Union, shown: bool) {
    let mut line = |level, text: &str| out.line(level, text, Some(one.span));
    let name = union.aliases.first().unwrap_or(&one.name);
    if let Some(from) = &union.from {
        line(0, &format!("pub use {from}::{};", one.name));
    } else {
        let mut names = one.variants.iter().map(|variant| &variant.name).chain([name]);
        if names.any(|name| is_lower_type(name)) {
            line(0, "#[allow(non_camel_case_types)]");
        }

        line(0, &format!("#[derive({})]", one.can.join(", ")));
        line(0, &format!("pub enum {name} {{"));
        for variant in &one.variants {
            line(1, &format!("{}({}),", variant.name, variant.fields[0].ty));
        }
        line(0, "}");

        for variant in &one.variants {
            let ty = &variant.fields[0].ty;
            line(0, &format!("\nimpl From<{ty}> for {name} {{"));
            line(1, &format!("fn from(value: {ty}) -> Self {{"));
            line(2, &format!("Self::{}(value)", variant.name));
            line(1, "}");
            line(0, "}");
        }

        if union.compare_numbers {
            equality(&mut line, one, name);
        }
        if union.hash_numbers {
            hashing(&mut line, one, name);
        }
    }

    let local = if union.from.is_some() { &one.name } else { name };
    for alias in union.aliases.iter().chain([&one.name]).filter(|alias| *alias != local) {
        // Whoever has the type need not use this name for it.
        line(0, "#[allow(unused_imports)]");
        line(0, &format!("pub use self::{local} as {alias};"));
    }
    if one.is_shown {
        text(&mut line, one, name, shown);
    }
}

/// Compares the numeric value even when the two variants differ.
fn equality(line: &mut impl FnMut(usize, &str), one: &Enum, name: &str) {
    line(0, &format!("\nimpl PartialEq for {name} {{"));
    line(1, "fn eq(&self, other: &Self) -> bool {");
    line(2, "match (self, other) {");
    for variant in &one.variants {
        let tag = &variant.name;
        line(3, &format!("(Self::{tag}(a), Self::{tag}(b)) => a == b,"));
    }

    let has = |tag| one.variants.iter().any(|v| v.name == tag);
    if has("Int") && has("Float") {
        line(3, "(Self::Int(i), Self::Float(f)) | (Self::Float(f), Self::Int(i)) => {");
        line(4, "crn::exact(*i, *f) == 0.0");
        line(3, "}");
    }

    if has("Int") && has("Bigint") {
        line(3, "(Self::Int(i), Self::Bigint(n)) | (Self::Bigint(n), Self::Int(i)) => {");
        line(4, "carnelian_std::bigint::integer(n) == Ok(*i)");
        line(3, "}");
    }
    if has("Bigint") && has("Float") {
        line(3, "(Self::Bigint(n), Self::Float(f)) | (Self::Float(f), Self::Bigint(n)) => {");
        line(4, "carnelian_std::bigint::compare(n, *f) == 0.0");
        line(3, "}");
    }

    let numbers = ["Int", "Float", "Bigint"].into_iter().filter(|tag| has(*tag)).count();
    if one.variants.len() > numbers {
        line(3, "_ => false,");
    }
    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Hashes equal int and bigint members with the same representation.
fn hashing(line: &mut impl FnMut(usize, &str), one: &Enum, name: &str) {
    line(0, &format!("\nimpl Eq for {name} {{}}"));
    line(0, &format!("\nimpl std::hash::Hash for {name} {{"));
    line(1, "fn hash<H: std::hash::Hasher>(&self, state: &mut H) {");
    line(2, "match self {");

    line(3, "Self::Int(i) => carnelian_std::bigint::BigInt::from(*i).hash(state),");
    for variant in &one.variants {
        if variant.name != "Int" {
            line(3, &format!("Self::{}(value) => value.hash(state),", variant.name));
        }
    }
    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Shows the member itself, quoting text inside collections.
fn text(line: &mut impl FnMut(usize, &str), one: &Enum, name: &str, shown: bool) {
    line(0, &format!("\nimpl crn::Repr for {name} {{"));
    line(1, "fn write(&self, out: &mut String) {");
    line(2, "match self {");

    for variant in &one.variants {
        let tag = &variant.name;
        if tag == "Bytes" {
            line(3, "Self::Bytes(value) => crn::Repr::write(&crn::Bytes(value), out),");
        } else {
            line(3, &format!("Self::{tag}(value) => crn::Repr::write(value, out),"));
        }
    }
    line(2, "}");
    line(1, "}");
    line(0, "}");

    if shown {
        line(0, &format!("\nimpl crn::Shown for {name} {{"));
        line(1, "fn shown(&self) -> String {");
        line(2, "match self {");

        for variant in &one.variants {
            let tag = &variant.name;
            if tag == "Bytes" {
                line(3, "Self::Bytes(value) => crn::repr(&crn::Bytes(value)),");
            } else {
                line(3, &format!("Self::{tag}(value) => crn::Shown::shown(value),"));
            }
        }
        line(2, "}");
        line(1, "}");
        line(0, "}");
    }
}
