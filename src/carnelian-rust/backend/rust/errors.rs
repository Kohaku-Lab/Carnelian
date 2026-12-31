//! Errors, and types for one of several.

use crate::backend::rust::declarations::public;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{ErrorSet, Struct};
use crate::layout::{has_upper, is_lower_type};

/// Writes an error: what it holds, how it is made, and how it is shown.
pub fn error(out: &mut Rust, one: &Struct, contexts: bool) {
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

    out.line(0, &format!("#[derive(Clone, Debug)]\n{allow}{public}struct {name} {{"), origin);
    for field in &one.fields {
        out.line(1, &format!("pub {}: {},", field.name, field.ty), Some(field.span));
    }

    let mut field = String::from("cause");
    while one.fields.iter().any(|one| one.name == field) {
        field.push('_');
    }
    let (pointer, bounds) = cause(one);
    let ty = format!("{pointer}<dyn std::error::Error{bounds}>");
    out.line(1, &format!("{field}: Option<{ty}>,"), origin);

    let first = if contexts { context_field(out, one) } else { String::new() };
    let names = format!("{names}{first}");
    out.line(0, &error_impls(one, &params, &names, upper_local, &field), origin);
    if contexts {
        context_methods(out, one);
    }
}

/// The private sequence of errors from earlier exits.
fn context_field(out: &mut Rust, one: &Struct) -> String {
    let ty = if one.local_cause { "LocalPrior" } else { "Prior" };
    out.line(1, &format!("__prior: Vec<crn::{ty}>,"), Some(one.span));
    "__prior: Vec::new(), ".to_owned()
}

/// The errors that preceded this error, without changing its cause.
fn context_methods(out: &mut Rust, one: &Struct) {
    let name = &one.name;
    let (ty, borrow) = if one.local_cause {
        ("LocalPrior", "value.error()")
    } else {
        ("Prior", "value.as_ref() as _")
    };
    let boxed = if one.local_cause {
        "crn::LocalPrior::Local(std::rc::Rc::new(self))"
    } else {
        "std::sync::Arc::new(self)"
    };

    let code = format!(
        "\nimpl {name} {{
    pub fn contexts(&self) -> impl Iterator<Item = &(dyn std::error::Error + 'static)> {{
        self.__prior.iter().map(|value| {borrow})
    }}
    #[doc(hidden)]
    pub fn __history(self) -> Vec<crn::{ty}> {{
        let mut history = self.__prior.clone();
        history.insert(0, {boxed});
        history
    }}

    #[doc(hidden)]
    pub fn __during(mut self, mut earlier: Vec<crn::{ty}>, append: bool) -> Self {{
        if append {{ self.__prior.append(&mut earlier); }}
        else {{ earlier.append(&mut self.__prior); self.__prior = earlier; }}
        self
    }}
}}"
    );
    out.line(0, &code, Some(one.span));

    if !one.local_cause {
        let traits = format!(
            "impl crn::Pending for {name} {{
    fn error(&self) -> &dyn std::error::Error {{ self }}
    fn history(self) -> Vec<crn::Prior> {{ self.__history() }}
}}
impl crn::Cleanup for {name} {{
    fn earlier(self, history: Vec<crn::Prior>) -> Self {{ self.__during(history, false) }}
}}"
        );
        out.line(0, &traits, Some(one.span));
    }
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

/// Writes a type that is one of several errors.
pub fn error_set(out: &mut Rust, one: &ErrorSet, module: &crate::form::rust::Module) {
    let (name, origin) = (&one.name, Some(one.span));
    for alias in &one.aliases {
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
    pending_error(out, one, module);
}

/// An error set that can be closed without converting or erasing its payloads.
fn pending_error(out: &mut Rust, one: &ErrorSet, module: &crate::form::rust::Module) {
    let (name, origin) = (&one.name, Some(one.span));
    let each = |f: fn(&str) -> String| one.errors.iter().map(|(e, _)| f(e)).collect::<String>();
    let supported = |ty: &str| {
        ty == "std::io::Error"
            || module.structs.iter().any(|s| s.is_error && !s.local_cause && s.name == ty)
    };

    if one.cleanup {
        let arms =
            each(|e| format!("Self::{e}(v) => Self::{e}(crn::Cleanup::earlier(v, history)),"));
        let text = format!("impl crn::Cleanup for {name} {{ fn earlier(self, history: Vec<crn::Prior>) -> Self {{ match self {{ {arms} }} }} }}");
        out.line(0, &text, origin);
    }

    if module.needs.contexts && one.errors.iter().all(|(_, ty)| supported(ty)) {
        let borrow = each(|e| format!("Self::{e}(value) => value,"));
        let take = each(|e| format!("Self::{e}(value) => crn::Pending::history(value),"));
        let text = format!(
            "impl crn::Pending for {name} {{
            fn error(&self) -> &dyn std::error::Error {{ match self {{ {borrow} }} }}
            fn history(self) -> Vec<crn::Prior> {{ match self {{ {take} }} }}
        }}"
        );
        out.line(0, &text, origin);
    }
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
pub fn parse_error(out: &mut Rust, other: &str) {
    let value = "Self { message: error.message, __prior: error.__prior }";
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
