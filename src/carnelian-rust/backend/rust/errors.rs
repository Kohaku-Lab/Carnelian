//! Errors, and types for one of several.

use crate::backend::rust::declarations::public;
use crate::backend::rust::text::Rust;
use crate::form::rust::{ErrorSet, Pointers, Struct};
use crate::layout::{has_upper, is_lower_type};

/// How an error and its cause are held in this module.
struct Cause {
    traits: &'static str,
    ty: &'static str,
    input: &'static str,
    store: &'static str,
}

impl Cause {
    /// A copy of an error keeps the same cause.
    fn for_module(out: &Rust) -> Self {
        if out.pointers == Pointers::Spelled {
            return Self {
                traits: "Debug",
                ty: "Box<dyn std::error::Error + Send + Sync>",
                input: "impl Into<Box<dyn std::error::Error + Send + Sync>>",
                store: "cause.into()",
            };
        }

        Self {
            traits: "Clone, Debug",
            ty: "std::rc::Rc<dyn std::error::Error>",
            input: "impl std::error::Error + 'static",
            store: "std::rc::Rc::new(cause)",
        }
    }
}

/// Writes an error: what it holds, how it is made, and how it is shown.
pub fn error(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let (public, name) = (public(one.public), &one.name);

    let list = |form: fn(&crate::form::rust::Field) -> String| -> Vec<String> {
        one.fields.iter().map(form).collect()
    };
    let params = list(|field| format!("{}: {}", field.local, field.ty)).join(", ");
    let names = list(|field| format!("{}, ", field.with_local())).concat();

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

    let cause = Cause::for_module(out);
    let traits = cause.traits;
    out.line(0, &format!("#[derive({traits})]\n{allow}{public}struct {name} {{"), origin);
    for field in &one.fields {
        out.line(1, &format!("pub {}: {},", field.name, field.ty), Some(field.span));
    }

    let mut field = String::from("cause");
    while one.fields.iter().any(|one| one.name == field) {
        field.push('_');
    }
    out.line(1, &format!("{field}: Option<{}>,", cause.ty), origin);
    out.line(0, &error_impls(one, &params, &names, upper_local, cause, &field), origin);
}

/// The `new`, `because`, `Display`, and `Error` implementations for an error struct.
fn error_impls(
    one: &Struct,
    params: &str,
    names: &str,
    upper: bool,
    cause: Cause,
    field: &str,
) -> String {
    let name = &one.name;
    let Cause { input, store, .. } = cause;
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
    pub fn because(mut self, cause: {input}) -> Self {{
        self.{field} = Some({store});
        self
    }}
}}

impl std::fmt::Display for {name} {{
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        {}
    }}
}}

impl std::error::Error for {name} {{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {{
        self.{field}.as_ref().map(|cause| cause.as_ref() as _)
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
    if one.is_shown {
        return "out.write_str(&crn::repr(self))".to_owned();
    }

    let holds: Vec<String> =
        one.fields.iter().map(|field| format!("{}={{:?}}", field.written)).collect();
    let values: String = one.fields.iter().map(|field| format!(", self.{}", field.name)).collect();
    format!("write!(out, \"{name}({})\"{values})", holds.join(", "))
}

/// Writes a type that is one of several errors.
pub fn error_set(out: &mut Rust, one: &ErrorSet) {
    let origin = Some(one.span);
    let name = &one.name;
    let each = |form: &dyn Fn(&str, &str) -> String| -> String {
        one.errors.iter().map(|(error, ty)| form(error, ty)).collect()
    };

    let cases = each(&|error, ty| format!("    {error}({ty}),\n"));
    let shown =
        each(&|error, _| format!("            {name}::{error}(error) => error.fmt(out),\n"));
    let sources =
        each(&|error, _| format!("            {name}::{error}(error) => error.source(),\n"));

    let text = format!(
        "\
#[derive(Debug)]
{}enum {name} {{
{cases}}}

impl std::fmt::Display for {name} {{
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        match self {{
{shown}        }}
    }}
}}

impl std::error::Error for {name} {{
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {{
        match self {{
{sources}        }}
    }}
}}",
        public(one.public)
    );
    out.line(0, &text, origin);

    conversions(out, one);
}

/// Writes how the errors, and smaller sets of them, turn into this type.
fn conversions(out: &mut Rust, one: &ErrorSet) {
    let origin = Some(one.span);
    let name = &one.name;

    for (error, ty) in &one.errors {
        out.line(0, &format!("\n{}", from(ty, name, &format!("{name}::{error}(error)"))), origin);
    }

    for ty in &one.parses {
        let value = format!("{name}::ParseError(error.into())");
        out.line(0, &format!("\n{}", from(ty, name, &value)), origin);
    }

    for (other, errors) in &one.from {
        let case = |error: &String| {
            let is_near = error == "ParseError" && other.contains("::");
            let given = if is_near { "error.into()" } else { "error" };
            format!("            {other}::{error}(error) => {name}::{error}({given}),\n")
        };
        let cases: String = errors.iter().map(case).collect();
        let value = format!("match error {{\n{cases}        }}");
        out.line(0, &format!("\n{}", from(other, name, &value)), origin);
    }
}

/// Writes how the `ParseError` of another file becomes the one of this file.
pub fn parse_error(out: &mut Rust, other: &str) {
    let value = "Self { message: error.message }";
    out.line(0, &format!("\n{}", from(other, "crn::ParseError", value)), None);
}

/// `impl From<other> for name`, which gives `value` for an `error`.
fn from(other: &str, name: &str, value: &str) -> String {
    format!(
        "\
impl From<{other}> for {name} {{
    fn from(error: {other}) -> Self {{
        {value}
    }}
}}"
    )
}
