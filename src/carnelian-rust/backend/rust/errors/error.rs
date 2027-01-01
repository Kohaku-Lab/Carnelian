//! The class of an error.

use crate::backend::rust::declarations::public;
use crate::backend::rust::errors::{history, kinds};
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Field, Struct};
use crate::layout::{has_upper, is_lower_type};
use crate::program::Needs;

/// Writes an error: what it holds, how it is made, and how it is shown.
pub fn error(out: &mut Rust, one: &Struct, needs: &Needs) {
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

    let is_plain = !one.error.is_open && *name == one.written;
    let derived = if is_plain { "Clone, Debug" } else { "Clone" };
    out.line(0, &format!("#[derive({derived})]\n{allow}{public}struct {name} {{"), origin);
    for field in &one.fields {
        out.line(1, &format!("pub {}: {},", field.name, field.ty), Some(field.span));
    }

    names += &hidden(out, one, needs);
    out.line(0, &error_impls(one, &params, &names, upper_local), origin);
    if !is_plain {
        out.line(0, &format!("\n{}", debug(one)), origin);
    }
    if needs.contexts {
        history::methods(out, one);
    }
    kinds::kinds(out, one, needs);
}

/// Writes the fields that nobody of the program sees. Gives how a new error fills them.
fn hidden(out: &mut Rust, one: &Struct, needs: &Needs) -> String {
    let origin = Some(one.span);
    let mut names = String::new();
    if one.error.is_caused {
        let field = &one.error.cause;
        out.line(1, &format!("{field}: Option<{}>,", pointer(one)), origin);
        names += &format!("{field}: None, ");
    }

    if needs.contexts {
        names += &history::field(out, one);
    }
    if one.error.is_open {
        let (slot, kind) = (&one.error.slot, &one.error.kind);
        out.line(1, &format!("{slot}: Option<Box<dyn {kind}>>,"), origin);
        names += &format!("{slot}: None, ");
    }
    names
}

/// The type of what caused an error.
fn pointer(one: &Struct) -> &'static str {
    if one.local_cause {
        "std::rc::Rc<dyn std::error::Error>"
    } else {
        "std::sync::Arc<dyn std::error::Error + Send + Sync>"
    }
}

/// The `new`, `because`, `Display`, and `Error` implementations for an error struct.
fn error_impls(one: &Struct, params: &str, names: &str, upper: bool) -> String {
    let name = &one.name;
    let allow = if upper { "    #[allow(non_snake_case)]\n" } else { "" };
    let inside = match one.error.is_open {
        true => "if let Some(one) = self.__whole() {\n            return write!(out, \"{one}\");\n        }\n        ",
        false => "",
    };

    let names = names.trim_end_matches(", ");
    format!(
        "\
}}

impl {name} {{
{allow}    pub fn new({params}) -> Self {{
        Self {{ {names} }}
    }}{}{}
}}

impl std::fmt::Display for {name} {{
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        {inside}{}
    }}
}}

impl std::error::Error for {name} {{{}}}",
        because(one),
        named(one),
        shown(one),
        source(one)
    )
}

/// The `Debug` of an error that begins with its name in the program, or with that of the one in its place.
fn debug(one: &Struct) -> String {
    let inside = match one.error.is_open {
        true => "if let Some(one) = self.__whole() {\n            return std::fmt::Debug::fmt(&one, out);\n        }\n        ",
        false => "",
    };

    let cause = one.error.is_caused.then_some(&one.error.cause);
    let names = one.fields.iter().map(|field| &field.name).chain(cause);
    let fields: String = names.map(|name| format!(".field({name:?}, &self.{name})")).collect();
    format!(
        "\
impl std::fmt::Debug for {} {{
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{
        {inside}out.debug_struct({:?}){fields}.finish()
    }}
}}",
        one.name, one.written
    )
}

/// How an error gets its cause, where a program ever gives it one.
fn because(one: &Struct) -> String {
    if !one.error.is_caused {
        return String::new();
    }

    let (field, pointer) = (&one.error.cause, pointer(one));
    if one.error.is_open || one.error.through_parent || one.error.clears {
        let below = if one.error.is_open {
            let slot = &one.error.slot;
            format!("if let Some(one) = &mut self.{slot} {{\n            one.__replace_cause(cause);\n            return;\n        }}\n        ")
        } else {
            String::new()
        };
        return format!(
            "

    /// The same error with what caused it.
    pub fn because(self, cause: {pointer}) -> Self {{
        self.__set_cause(Some(cause))
    }}

    /// The same value with an optional replacement cause.
    #[doc(hidden)]
    pub fn __set_cause(mut self, cause: Option<{pointer}>) -> Self {{
        self.__assign_cause(cause);
        self
    }}

    /// The cause of the innermost value.
    #[doc(hidden)]
    pub fn __assign_cause(&mut self, cause: Option<{pointer}>) {{
        {below}self.{field} = cause;
    }}"
        );
    }

    format!(
        "

    /// The same error with what caused it.
    pub fn because(mut self, cause: {pointer}) -> Self {{
        self.{field} = Some(cause);
        self
    }}"
    )
}

/// What caused an error, or the one in its place.
fn source(one: &Struct) -> String {
    let (slot, field) = (&one.error.slot, &one.error.cause);

    let own = format!("self.{field}.as_ref().map(|cause| cause.as_ref() as _)");
    let below = format!("self.{slot}.as_ref().and_then(|one| one.source())");

    let value = match (one.error.is_open, one.error.is_caused) {
        (false, false) => return String::new(),
        (false, true) => own,
        (true, false) => below,
        (true, true) => format!("if let Some(one) = &self.{slot} {{\n            return one.source();\n        }}\n        {own}"),
    };
    format!("\n    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {{\n        {value}\n    }}\n")
}

/// The line that shows an error: what it says itself, its message, or its name and what it holds.
fn shown(one: &Struct) -> String {
    if one.abilities.says_text {
        return "out.write_str(&self.text())".to_owned();
    }
    if one.fields.len() == 1 && one.fields[0].written == "message" {
        return "out.write_str(&self.message)".to_owned();
    }

    let (template, values) = holds(one);
    format!("write!(out, {template}{values})")
}

/// What `repr` gives of an error that `str` shows in another way.
fn named(one: &Struct) -> String {
    if !one.error.is_named {
        return String::new();
    }

    let (template, values) = match one.fields.as_slice() {
        // Nobody wrote a name for the only text that it has.
        [field] if field.written == "message" => {
            let text = format!("crn::repr(&self.{})", field.name);
            (format!("\"{}({{}})\"", one.written), format!(", {text}"))
        }
        _ => holds(one),
    };
    format!(
        "

    /// What `repr` gives.
    #[doc(hidden)]
    #[allow(dead_code)]
    pub fn __named(&self) -> String {{
        format!({template}{values})
    }}"
    )
}

/// The template with the name of an error and what it holds, and the values for that.
fn holds(one: &Struct) -> (String, String) {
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

    (format!("\"{}({})\"", one.written, holds.join(", ")), values)
}
