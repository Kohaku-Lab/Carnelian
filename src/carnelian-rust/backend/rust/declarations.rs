//! A file, its types and its functions.

use crate::backend::rust::docs::doc;
use crate::backend::rust::errors::{error, error_set, parse_error};
use crate::backend::rust::helpers;
use crate::backend::rust::statements::block;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Const, Enum, Function, Module, Struct};
use crate::source::SourceFile;

/// The text of a Rust file that comes from `file`.
pub fn print(module: &Module, file: &SourceFile) -> Rust {
    let mut out = Rust::default();

    let name = (!module.stands_alone).then_some(file.name.as_str());

    // What the file is, and what it shows.
    if let Some(name) = name {
        let head = format!("// Made by Carnelian from {name}. Change that file, not this one.");
        out.line(0, &head, None);
    }

    if module.doc.is_some() {
        if name.is_some() {
            out.line(0, "", None);
        }
        doc(&mut out, 0, "//!", &module.doc, None);
    }

    for shown in &module.shows {
        out.line(0, &format!("\npub use crn::{shown};"), None);
    }

    types(&mut out, module);
    module.parses.iter().for_each(|other| parse_error(&mut out, other));
    for one in &module.error_sets {
        out.line(0, "", None);
        error_set(&mut out, one);
    }
    for one in &module.functions {
        out.line(0, "", None);
        function(&mut out, 0, one);
    }

    module.shown_structs.iter().for_each(|one| shown(&mut out, one));
    module.shown_enums.iter().for_each(|one| variants_shown(&mut out, one));

    let has_tests = module.functions.iter().any(|one| one.is_test);
    helpers::write(&mut out, &module.helpers, name, has_tests);
    out
}

/// Writes the values of the whole file, its enums and its classes.
fn types(out: &mut Rust, module: &Module) {
    for one in &module.consts {
        out.line(0, "", None);
        constant(out, one);
    }
    for one in &module.enums {
        out.line(0, "", None);
        enumeration(out, one);
    }

    for one in &module.structs {
        out.line(0, "", None);
        doc(out, 0, "///", &one.doc, Some(one.span));
        match one.is_error {
            true => {
                error(out, one);
                error_methods(out, one);
            }
            false => class(out, one),
        }

        if one.is_shown {
            shown(out, one);
        }
    }
}

/// Writes a value that has a name in the whole file.
fn constant(out: &mut Rust, one: &Const) {
    let (public, name, ty) = (public(one.public), &one.name, &one.ty);
    let given = value(&one.value, 0);

    let line = match one.is_made {
        false => format!("{public}const {name}: {ty} = {given};"),
        true => {
            let lock = "std::sync::LazyLock";
            format!("{public}static {name}: {lock}<{ty}> = {lock}::new(|| {given});")
        }
    };
    out.line(0, &line, Some(one.span));
}

/// Writes an enum with its variants and methods.
fn enumeration(out: &mut Rust, one: &Enum) {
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
        for (at, method) in one.methods.iter().enumerate() {
            if at > 0 {
                out.line(0, "", None);
            }
            function(out, 1, method);
        }
        out.line(0, "}", origin);
    }

    if one.is_shown {
        variants_shown(out, one);
    }
}

/// Writes how a value of an enum is written as text, which is how the program makes it.
fn variants_shown(out: &mut Rust, one: &Enum) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));

    line(0, &format!("\nimpl crn::Repr for {} {{", one.name));
    line(1, "fn write(&self, out: &mut String) {");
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

/// Writes a struct and its `new`.
fn class(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let names: Vec<&str> = one.fields.iter().map(|field| field.name.as_str()).collect();
    let params: Vec<String> =
        one.fields.iter().map(|field| format!("{}: {}", field.name, field.ty)).collect();

    // What it holds.
    out.line(0, "#[derive(Clone, Debug, PartialEq)]", origin);
    out.line(0, &format!("{}struct {} {{", public(one.public), one.name), origin);
    for (field, param) in one.fields.iter().zip(&params) {
        out.line(1, &format!("{}{param},", public(field.public)), Some(field.span));
    }
    out.line(0, "}\n", origin);

    // How it is made.
    let mut line = |deep: usize, text: &str| out.line(deep, text, origin);
    line(0, &format!("impl {} {{", one.name));
    line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")));
    line(2, &format!("Self {{ {} }}", names.join(", ")).replace("{  }", "{}"));
    line(1, "}");
    for method in &one.methods {
        out.line(0, "", None);
        function(out, 1, method);
    }
    out.line(0, "}", origin);
}

/// Writes how an object is written as text, which is how the program makes it.
fn shown(out: &mut Rust, one: &Struct) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));

    line(0, &format!("\nimpl crn::Repr for {} {{", one.name));
    line(1, "fn write(&self, out: &mut String) {");
    line(2, &format!("*out += \"{}(\";", one.written));

    for (at, field) in one.fields.iter().enumerate() {
        let before = if at > 0 { ", " } else { "" };
        let name = field.name.trim_start_matches("r#");
        line(2, &format!("*out += \"{before}{name}=\";"));
        line(2, &format!("crn::Repr::write(&self.{}, out);", field.name));
    }

    line(2, "*out += \")\";");
    line(1, "}");
    line(0, "}");
}

/// Writes the methods of an error, which has other ones beside them.
fn error_methods(out: &mut Rust, one: &Struct) {
    if one.methods.is_empty() {
        return;
    }

    out.line(0, &format!("\nimpl {} {{", one.name), Some(one.span));
    for (at, method) in one.methods.iter().enumerate() {
        if at > 0 {
            out.line(0, "", None);
        }
        function(out, 1, method);
    }
    out.line(0, "}", Some(one.span));
}

/// Writes a function that stands `deep` steps from the left edge.
fn function(out: &mut Rust, deep: usize, one: &Function) {
    let origin = Some(one.span);
    let head = head(one);
    doc(out, deep, "///", &one.doc, origin);
    if one.is_replaced {
        out.line(deep, "#[allow(unused_assignments)]", origin);
    }
    if one.is_test {
        out.line(deep, "#[cfg(test)]\n#[test]", origin);
    }

    if one.body.is_empty() {
        return out.line(deep, &format!("{head} {{}}"), origin);
    }

    out.line(deep, &format!("{head} {{"), origin);
    block(out, deep + 1, &one.body);
    out.line(deep, "}", origin);
}

/// The first line of a function, up to its brace.
fn head(one: &Function) -> String {
    let params = one.params.iter().map(|param| format!("{}: {}", param.name, param.ty));
    let params: Vec<String> = one.receiver.map(str::to_owned).into_iter().chain(params).collect();
    let gives = match &one.gives {
        Some(ty) => format!(" -> {ty}"),
        None => String::new(),
    };

    format!("{}fn {}({}){gives}", public(one.public), one.name, params.join(", "))
}

/// The word before something that other modules may use.
pub fn public(is_public: bool) -> &'static str {
    if is_public {
        "pub "
    } else {
        ""
    }
}
