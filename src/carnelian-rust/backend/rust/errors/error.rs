//! The class of an error.

use crate::backend::rust::declarations::public;
use crate::backend::rust::errors::{history, kinds};
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Field, Struct};
use crate::layout::{has_upper, is_lower_type};

/// Writes an error: what it holds, how it is made, and how it is shown.
pub fn error(out: &mut Rust, one: &Struct, contexts: bool) {
    let origin = Some(one.span);
    let (public, name) = (public(one.public), &one.name);

    let list =
        |form: fn(&Field) -> String| -> Vec<String> { one.fields.iter().map(form).collect() };
    let params = list(|field| format!("{}: {}", field.local, field.ty)).join(", ");
    let mut names = list(|field| format!("{}, ", field.with_local())).concat();

    // What it holds.
    let upper = one.fields.iter().any(|field| has_upper(&field.name));
    let upper_local = one.fields.iter().any(|field| has_upper(&field.local));
    let mut allow = String::new();
    if upper {
        allow.push_str("#[allow(non_snake_case)]\n");
    }
    if is_lower_type(name) {
        allow.push_str("#[allow(non_camel_case_types)]\n");
    }

    out.line(0, &format!("#[derive(Clone, Debug)]\n{allow}{public}struct {name} {{"), origin);
    for field in &one.fields {
        out.line(1, &format!("pub {}: {},", field.name, field.ty), Some(field.span));
    }

    let field = &one.error.cause;
    let (pointer, bounds) = cause(one);
    let ty = format!("{pointer}<dyn std::error::Error{bounds}>");
    out.line(1, &format!("{field}: Option<{ty}>,"), origin);

    if contexts {
        names += &history::field(out, one);
    }
    if one.error.is_open {
        let (slot, kind) = (&one.error.slot, &one.error.kind);
        out.line(1, &format!("{slot}: Option<Box<dyn {kind}>>,"), origin);
        names += &format!("{slot}: None, ");
    }

    out.line(0, &error_impls(one, &params, &names, upper_local, field), origin);
    if contexts {
        history::methods(out, one);
    }
    kinds::kinds(out, one, contexts);
}

/// The pointer and the requirements of every concrete cause.
fn cause(one: &Struct) -> (&'static str, &'static str) {
    if one.local_cause {
        ("std::rc::Rc", "")
    } else {
        ("std::sync::Arc", " + std::marker::Send + std::marker::Sync")
    }
}

/// The `new`, `because`, `Display`, and `Error` implementations for an error struct.
fn error_impls(one: &Struct, params: &str, names: &str, upper: bool, field: &str) -> String {
    let name = &one.name;
    let (pointer, bounds) = cause(one);
    let by_pointer = match one.error.is_cause {
        true => format!("\n\n    /// The same, for a cause that is known by its pointer.\n    #[doc(hidden)]\n    #[allow(dead_code)]\n    pub fn __because(mut self, cause: {pointer}<dyn std::error::Error{bounds}>) -> Self {{\n        self.{field} = Some(cause);\n        self\n    }}"),
        false => String::new(),
    };

    // The one in its place says both.
    let (inside, source) = match one.error.is_open {
        true => (
            "if let Some(one) = self.__whole() {\n            return write!(out, \"{one}\");\n        }\n        ",
            format!("if let Some(one) = &self.{} {{\n            return one.source();\n        }}\n        ", one.error.slot),
        ),
        false => ("", String::new()),
    };

    let allow = if upper { "    #[allow(non_snake_case)]\n" } else { "" };
    format!(
        "\
}}

impl {name} {{
{allow}    pub fn new({params}) -> Self {{
        Self {{ {names}{field}: None }}
    }}

    /// The same error with what caused it.
    #[allow(dead_code)]
    pub fn because(mut self, cause: impl std::error::Error{bounds} + 'static) -> Self {{
        self.{field} = Some({pointer}::new(cause));
        self
    }}{by_pointer}
}}

impl std::fmt::Display for {name} {{
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        {inside}{}
    }}
}}

impl std::error::Error for {name} {{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {{
        {source}self.{field}.as_ref().map(|cause| cause.as_ref() as _)
    }}
}}",
        shown(one)
    )
}

/// The line that shows an error: what it says itself, its message, or its name and what it holds.
fn shown(one: &Struct) -> String {
    let name = &one.written;
    if one.abilities.says_text {
        return "out.write_str(&self.text())".to_owned();
    }
    if one.fields.len() == 1 && one.fields[0].written == "message" {
        return format!(
            "out.write_str(if self.message.is_empty() {{ \"{name}\" }} else {{ &self.message }})"
        );
    }

    let mut holds = Vec::new();
    let mut values = String::new();

    for field in &one.fields {
        let item = format!("self.{}", field.name);
        if field.is_number {
            holds.push(format!("{}={{:?}}", field.written));
            values.push_str(&format!(", {item}"));
        } else {
            let item = field.repr_expr.as_ref().map(|expr| value(expr, 0)).unwrap_or(item);
            holds.push(format!("{}={{}}", field.written));
            values.push_str(&format!(", crn::repr(&{item})"));
        }
    }

    format!("write!(out, \"{name}({})\"{values})", holds.join(", "))
}
