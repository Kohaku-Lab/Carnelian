//! Enums.

use crate::backend::rust::declarations::functions::public;
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::docs::doc;
use crate::backend::rust::text::Rust;
use crate::lower::forms::Enum;

/// Writes an enum with its variants and methods.
pub fn enumeration(out: &mut Rust, one: &Enum) {
    let origin = Some(one.span);
    doc(out, 0, "///", &one.doc, origin);
    out.line(0, &format!("#[derive({})]", one.can.join(", ")), origin);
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

    if !one.methods.is_empty() {
        out.line(0, &format!("\nimpl {} {{", one.name), origin);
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
    line(1, "fn write(&self, out: &mut String) {");
    if one.abilities.says_repr {
        line(2, "*out += &self.repr();");
        line(1, "}");
        return line(0, "}");
    }

    line(2, "match self {");
    for variant in &one.variants {
        let (head, written) = (&variant.name, format!("{}.{}", one.written, variant.written));
        if variant.fields.is_empty() {
            line(3, &format!("Self::{head} => *out += \"{written}\","));
            continue;
        }

        let names: Vec<&str> = variant.fields.iter().map(|field| field.name.as_str()).collect();
        line(3, &format!("Self::{head} {{ {} }} => {{", names.join(", ")));
        line(4, &format!("*out += \"{written}(\";"));
        for (at, name) in names.iter().enumerate() {
            let before = if at > 0 { ", " } else { "" };
            line(4, &format!("*out += \"{before}{}=\";", name.trim_start_matches("r#")));
            let is_boxed = variant.fields[at].ty.starts_with("Box<");
            let given = if is_boxed { format!("{name}.as_ref()") } else { name.to_string() };
            line(4, &format!("crn::Repr::write({given}, out);"));
        }

        line(4, "*out += \")\";");
        line(3, "}");
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}
