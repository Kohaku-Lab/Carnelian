//! One of several errors, and how others turn into it.

use crate::backend::rust::declarations::public;
use crate::backend::rust::errors::history;
use crate::backend::rust::text::Rust;
use crate::form::rust::{ErrorSet, Module};
use crate::layout::{allow_type, is_lower_type};

/// Writes a type that is one of several errors.
pub fn error_set(out: &mut Rust, one: &ErrorSet, module: &Module) {
    let (name, origin) = (&one.name, Some(one.span));
    for alias in &one.aliases {
        out.attribute(0, allow_type(alias), origin);
        out.line(0, &format!("pub type {alias} = {name};"), origin);
    }
    let each = |form: &dyn Fn(&str, &str) -> String| -> String {
        one.errors.iter().map(|(error, ty)| form(error, ty)).collect()
    };

    let cases = each(&|error, ty| format!("    {error}({ty}),\n"));
    let shown =
        each(&|error, _| format!("            {name}::{error}(error) => error.fmt(out),\n"));
    let sources =
        each(&|error, _| format!("            {name}::{error}(error) => error.source(),\n"));

    let others = one.errors.iter().map(|(error, _)| error).find(|error| is_lower_type(error));
    let allow = allow_type(others.unwrap_or(name));
    let text = format!(
        "\
#[derive(Debug)]
{allow}{}enum {name} {{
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
    history::set(out, one, module);
}

/// Writes how the errors, and smaller sets of them, turn into this type.
fn conversions(out: &mut Rust, one: &ErrorSet) {
    let (name, origin) = (&one.name, Some(one.span));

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
pub fn parse_error(out: &mut Rust, other: &str, history: bool) {
    let value = &crate::form::rust::Module::parse_error("Self", "error", history);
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
