//! Copies of objects that have nothing in common with them.

use crate::backend::rust::text::Rust;
use crate::form::rust::{Enum, Struct};
use crate::layout::{allow_names, allow_type, copy_name, implementing};
use crate::source::Span;

/// Writes how an object is copied with everything in it.
pub fn of_class(out: &mut Rust, one: &Struct) {
    let (name, args) = (&one.data, &one.abilities.args);
    let generics = one.abilities.generics.replace(": Clone", ": Clone + carnelian_std::Apart");
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    let of = format!("carnelian_std::Apart for {name}{args} {{");
    line(0, &format!("\n{}", implementing(&generics, &of)));

    let open = args.trim_matches(['<', '>']).split(", ").filter(|one| !one.is_empty());
    let open: Vec<String> = open.map(|one| format!("{one}::GOES_ROUND")).collect();
    match (!one.rounds.fields.is_empty(), open.is_empty()) {
        (true, _) => line(1, "const GOES_ROUND: bool = true;\n"),
        (false, false) => line(1, &format!("const GOES_ROUND: bool = {};\n", open.join(" || "))),
        (false, true) => {}
    }
    if one.rounds.owns_keys {
        line(1, "const LATE: bool = true;\n");
    }

    let fields = one.members();
    made(&mut line, "apart_in", &fields);
    if !one.rounds.fields.is_empty() {
        line(0, "");
        made(&mut line, "begin", &fields);
        finish(&mut line, &one.rounds.fields);
    }
    line(0, "}");
}

/// Writes how an error is copied with everything in it. The one in its place has the same fields.
pub fn of_error(out: &mut Rust, one: &Struct) {
    let mut line = |deep, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl carnelian_std::Apart for {} {{", one.name));

    // Nobody knows here what one below it leads to.
    if one.error.is_open || !one.rounds.fields.is_empty() {
        line(1, "const GOES_ROUND: bool = true;\n");
    }

    line(1, "#[allow(unused_mut, unused_variables)]");
    line(1, "fn apart_in(&self, copies: &mut carnelian_std::Copies) -> Self {");
    line(2, "let mut copy = self.clone();");

    if one.error.is_open {
        line(2, "if let Some(one) = self.__whole() {");
        line(3, "let one = one.__apart(copies);");
        line(3, "one.__refill(&mut copy);");
        line(3, &format!("copy.{} = Some(one);", one.error.slot));
        line(3, "return copy;");
        line(2, "}");
    }

    for field in &one.fields {
        let name = &field.name;
        line(2, &format!("copy.{name} = carnelian_std::Apart::apart_in(&self.{name}, copies);"));
    }
    line(2, "copy");
    line(1, "}");
    line(0, "}");
}

/// Writes a function that makes an object of what the same function makes of each field.
fn made(line: &mut impl FnMut(usize, &str), name: &str, fields: &[&str]) {
    let copies = if fields.is_empty() { "_" } else { "copies" };

    line(1, &format!("fn {name}(&self, {copies}: &mut carnelian_std::Copies) -> Self {{"));
    if fields.is_empty() {
        line(2, "Self {}");
    } else {
        line(2, "Self {");
        for field in fields {
            let value = format!("carnelian_std::Apart::{name}(&self.{field}, copies)");
            line(3, &format!("{field}: {value},"));
        }
        line(2, "}");
    }
    line(1, "}");
}

/// Writes what fills an object that others can point to by now.
fn finish(line: &mut impl FnMut(usize, &str), fields: &[String]) {
    let gives = "impl FnOnce(&mut Self)";
    line(1, &format!("\nfn finish(&self, copies: &mut carnelian_std::Copies) -> {gives} {{"));
    for (at, field) in fields.iter().enumerate() {
        line(2, &format!("let made{at} = carnelian_std::Apart::rest(&self.{field}, copies);"));
    }

    line(2, "move |copy| {");
    for (at, field) in fields.iter().enumerate() {
        line(3, &format!("if let Some(made) = made{at} {{"));
        line(4, &format!("copy.{field} = made;"));
        line(3, "}");
    }
    line(2, "}");
    line(1, "}");
}

/// Writes how one of an enum is copied with everything in it.
pub fn of_enum(out: &mut Rust, one: &Enum) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl carnelian_std::Apart for {} {{", one.name));
    if one.goes_round {
        line(1, "const GOES_ROUND: bool = true;\n");
    }

    let is_used = one.variants.iter().any(|variant| !variant.fields.is_empty());
    let copies = if is_used { "copies" } else { "_" };
    line(1, &format!("fn apart_in(&self, {copies}: &mut carnelian_std::Copies) -> Self {{"));
    line(2, "match self {");

    for variant in &one.variants {
        let names: Vec<&str> = variant.fields.iter().map(|field| field.name.as_str()).collect();
        let parts: Vec<String> = names
            .iter()
            .map(|name| format!("{name}: carnelian_std::Apart::apart_in({name}, copies)"))
            .collect();
        let name = &variant.name;

        if one.union.is_some() {
            let part = "carnelian_std::Apart::apart_in(value, copies)";
            line(3, &format!("Self::{name}(value) => Self::{name}({part}),"));
            continue;
        }

        match names.is_empty() {
            true => line(3, &format!("Self::{name} => Self::{name},")),
            false => {
                let (names, parts) = (names.join(", "), parts.join(", "));
                line(3, &format!("Self::{name} {{ {names} }} => Self::{name} {{ {parts} }},"));
            }
        }
    }

    line(2, "}");
    line(1, "}");
    line(0, "}");
}

/// Copies a trait object into a new shared pointer through its concrete type.
pub fn of_any(out: &mut Rust, name: &str, word: &str, span: Span) {
    // An object may have several such traits.
    let method = copy_name(name);
    let (allow, says) = (allow_type(name), allow_names([method.as_str()]));
    let inside = says.replace('\n', "\n    ");

    let text = format!(
        "\
/// An independent copy of any `{name}`.
{allow}{word}trait {name}Apart {{
    /// The copy, as a part of a larger one.
    {inside}fn {method}(&self, copies: &mut carnelian_std::Copies) -> std::rc::Rc<dyn {name}>;
}}

impl<T: {name} + carnelian_std::Apart> {name}Apart for T {{
    {inside}fn {method}(&self, copies: &mut carnelian_std::Copies) -> std::rc::Rc<dyn {name}> {{
        std::rc::Rc::new(carnelian_std::Apart::apart_in(self, copies))
    }}
}}

impl carnelian_std::ApartRc for dyn {name} {{
    /// A separate object of the same kind, which is the same one wherever this one is.
    fn apart_rc(
        this: &std::rc::Rc<Self>,
        copies: &mut carnelian_std::Copies,
    ) -> std::rc::Rc<Self> {{
        copies.once(&**this, |copies| this.{method}(copies))
    }}
}}"
    );
    out.line(0, "", None);
    out.line(0, &text, Some(span));
}
