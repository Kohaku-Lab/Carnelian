//! Enums.

use crate::backend::rust::declarations::classes::class_consts;
use crate::backend::rust::declarations::functions::public;
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::docs::doc;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Enum, Variant};
use crate::lower::has_upper;

/// Writes an enum with its variants and methods.
pub fn enumeration(out: &mut Rust, one: &Enum) {
    let origin = Some(one.span);
    doc(out, 0, "///", &one.doc, origin);
    out.line(0, &format!("#[derive({})]", one.can.join(", ")), origin);
    let upper = one.variants.iter().any(|v| v.fields.iter().any(|f| has_upper(&f.name)));
    if upper {
        out.line(0, "#[allow(non_snake_case)]", origin);
    }
    out.line(0, &format!("{}enum {} {{", public(one.public), one.name), origin);

    for variant in &one.variants {
        let fields = variant.fields.iter().map(|field| format!("{}: {}", field.name, field.ty));
        let fields: Vec<String> = fields.collect();
        let line = match fields.is_empty() {
            true => format!("{},", variant.name),
            false => format!("{} {{ {} }},", variant.name, fields.join(", ")),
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
    if one.variants.iter().any(|v| v.fields.iter().any(|f| has_upper(&f.name))) {
        line(1, "#[allow(non_snake_case)]");
    }
    line(1, "fn write(&self, out: &mut String) {");
    if one.abilities.says_repr {
        line(2, "*out += &self.repr();");
        line(1, "}");
        return line(0, "}");
    }

    line(2, "match self {");
    for variant in &one.variants {
        let written = format!("{}.{}", one.written, variant.written);
        match variant.fields.is_empty() {
            true => line(3, &format!("Self::{} => *out += \"{written}\",", variant.name)),
            false => parts_shown(&mut line, variant, &written),
        }
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Writes the case for a variant with parts.
fn parts_shown(line: &mut impl FnMut(usize, &str), variant: &Variant, written: &str) {
    // The parts of a tuple have numbers, and get names here.
    let is_tuple = variant.fields[0].name == "0";
    let names = variant.fields.iter().map(|field| match is_tuple {
        true => format!("part_{}", field.name),
        false => field.name.clone(),
    });
    let names: Vec<String> = names.collect();

    let (head, parts) = (&variant.name, names.join(", "));
    match is_tuple {
        true => line(3, &format!("Self::{head}({parts}) => {{")),
        false => line(3, &format!("Self::{head} {{ {parts} }} => {{")),
    }
    line(4, &format!("*out += \"{written}(\";"));

    for (at, (name, field)) in names.iter().zip(&variant.fields).enumerate() {
        let before = if at > 0 { ", " } else { "" };
        match is_tuple {
            true if at == 0 => {}
            true => line(4, "*out += \", \";"),
            false => {
                line(4, &format!("*out += \"{before}{}=\";", field.written));
            }
        }

        match &field.repr_expr {
            Some(expr) => line(4, &format!("crn::Repr::write(&{}, out);", value(expr, 0))),
            None => {
                let is_boxed = field.ty.starts_with("Box<");
                let given = if is_boxed { format!("{name}.as_ref()") } else { name.clone() };
                line(4, &format!("crn::Repr::write({given}, out);"));
            }
        }
    }

    line(4, "*out += \")\";");
    line(3, "}");
}
