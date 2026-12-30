//! Enums.

use crate::backend::rust::declarations::classes::class_consts;
use crate::backend::rust::declarations::functions::public;
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::docs::doc;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Enum, Field, Variant};
use crate::layout::{has_upper, is_lower_type};

/// Writes an enum with its variants and methods.
pub fn enumeration(out: &mut Rust, one: &Enum) {
    let origin = Some(one.span);
    doc(out, 0, "///", &one.doc, origin);
    out.line(0, &format!("#[derive({})]", one.can.join(", ")), origin);
    let upper = one.variants.iter().any(|v| v.fields.iter().any(|f| has_upper(&f.name)));
    if upper {
        out.line(0, "#[allow(non_snake_case)]", origin);
    }
    let lower = is_lower_type(&one.name) || one.variants.iter().any(|v| is_lower_type(&v.name));
    if lower {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }
    out.line(0, &format!("{}enum {} {{", public(one.public), one.name), origin);

    for variant in &one.variants {
        // Parts without a name in the program have their places.
        let is_tuple = variant.fields.first().is_some_and(|field| field.name == "0");
        let fields = variant.fields.iter().map(|field| match is_tuple {
            true => field.ty.clone(),
            false => format!("{}: {}", field.name, field.ty),
        });
        let fields: Vec<String> = fields.collect();

        let line = match (fields.is_empty(), is_tuple) {
            (true, _) => format!("{},", variant.name),
            (_, true) => format!("{}({}),", variant.name, fields.join(", ")),
            _ => format!("{} {{ {} }},", variant.name, fields.join(", ")),
        };
        out.line(1, &line, Some(variant.span));
    }
    out.line(0, "}", origin);

    if !one.consts.is_empty() || !one.methods.is_empty() {
        out.line(0, &format!("\nimpl {} {{", one.name), origin);
        class_consts(out, &one.written, &one.consts);
        methods(out, &one.methods);
        out.line(0, "}", origin);
    }

    if one.is_shown {
        variants_shown(out, one);
    }
}

/// Writes how a value of an enum is written as text, which is how the program makes it.
pub fn variants_shown(out: &mut Rust, one: &Enum) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));

    line(0, &format!("\nimpl crn::Repr for {} {{", one.name));
    if one.variants.iter().any(|v| v.fields.iter().any(|f| has_upper(&f.local))) {
        line(1, "#[allow(non_snake_case)]");
    }
    let buf = repr_buffer(one);
    line(1, &format!("fn write(&self, {buf}: &mut String) {{"));
    if one.abilities.says_repr {
        line(2, &format!("*{buf} += &self.repr();"));
        line(1, "}");
        return line(0, "}");
    }

    line(2, "match self {");
    for variant in &one.variants {
        let written = format!("{}.{}", one.written, variant.written);
        match variant.fields.is_empty() {
            true => line(3, &format!("Self::{} => *{buf} += \"{written}\",", variant.name)),
            false => parts_shown(&mut line, variant, &written, &buf),
        }
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Picks `out` unless a variant field local is named `out`, avoiding shadowing the buffer.
fn repr_buffer(one: &Enum) -> String {
    let mut name = "out".to_owned();
    let has = |candidate: &str| {
        one.variants.iter().any(|v| v.fields.iter().any(|f| f.local == candidate))
    };
    while has(&name) {
        name.push('_');
    }
    name
}

/// Writes the case for a variant with parts.
fn parts_shown(line: &mut impl FnMut(usize, &str), variant: &Variant, written: &str, buf: &str) {
    // The parts of a tuple have numbers, and get names here.
    let is_tuple = variant.fields[0].name == "0";
    let names = variant.fields.iter().map(|field| match is_tuple {
        true => format!("part_{}", field.name),
        false => field.local.clone(),
    });
    let names: Vec<String> = names.collect();

    let head = &variant.name;
    match is_tuple {
        true => line(3, &format!("Self::{head}({}) => {{", names.join(", "))),
        false => {
            let parts: Vec<String> = variant.fields.iter().map(Field::with_local).collect();
            line(3, &format!("Self::{head} {{ {} }} => {{", parts.join(", ")));
        }
    }
    line(4, &format!("*{buf} += \"{written}(\";"));

    for (at, (name, field)) in names.iter().zip(&variant.fields).enumerate() {
        let before = if at > 0 { ", " } else { "" };
        match is_tuple {
            true if at == 0 => {}
            true => line(4, &format!("*{buf} += \", \";")),
            false => {
                line(4, &format!("*{buf} += \"{before}{}=\";", field.written));
            }
        }

        match &field.repr_expr {
            Some(expr) => line(4, &format!("crn::Repr::write(&{}, {buf});", value(expr, 0))),
            None => {
                let is_boxed = field.ty.starts_with("Box<");
                let given = if is_boxed { format!("{name}.as_ref()") } else { name.clone() };
                line(4, &format!("crn::Repr::write({given}, {buf});"));
            }
        }
    }

    line(4, &format!("*{buf} += \")\";"));
    line(3, "}");
}
