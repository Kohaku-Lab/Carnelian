//! Objects of Python that `pickle` can keep, or send to another process.
//!
//! Every class has a hidden method `__crn_unpickle`, which fills the fields without running `__init__`.
//!
//! - `values`: how a value goes, by its type

mod values;

use crate::backend::python::template::filled;
use crate::backend::rust::Rust;
use crate::form::rust::{PyClass, PyEnum, PyParam, PyVariant};
use crate::types::Type;

pub use values::Known;
use values::AT;

/// The methods of a class.
const CLASS: &str = include_str!("../sources/pickling/class.rs");
/// How its fields go, and come back.
const FIELDS: &str = include_str!("../sources/pickling/fields.rs");
/// The object of a class that others are a kind of.
const EXACT: &str = include_str!("../sources/pickling/exact.rs");
/// The methods of an enum.
const ENUM: &str = include_str!("../sources/pickling/enum.rs");

/// How its variants go.
const VARIANTS: &str = include_str!("../sources/pickling/variants.rs");

/// Writes the methods of a class that `pickle` calls.
pub fn class_methods(out: &mut Rust, one: &PyClass) {
    out.line(0, "", None);
    out.line(2, &filled(CLASS, &[("AT", AT), ("TYPE", &one.name)]), Some(one.span));
}

/// Writes how the fields of a class go, and how an object is made of them again.
pub fn class_fields(out: &mut Rust, one: &PyClass, known: &Known) {
    let (parts, made) =
        ways(&one.python, &one.fields, |_| false, known, |field| format!("&me.{}", field.name));

    // The names stand as texts of Rust.
    let python = format!("{:?}", one.python);
    let quoted = one.fields.iter().map(|field| format!("{:?}", field.python()));
    let quoted = quoted.collect::<Vec<_>>().join(", ");

    let handle = format!("super::{}", one.exact.as_ref().unwrap_or(&one.name));
    let exact = match one.exact {
        Some(_) => filled(EXACT, &[("EXACT", &handle), ("PYTHON", &one.python)]),
        None => String::new(),
    };

    let count = one.fields.len().to_string();
    let mut me = String::new();
    if parts.contains("pickled::") {
        me += &format!("use {AT} as pickled;\n        ");
    }
    if !parts.contains("me.") {
        me += "let _ = me;\n        ";
    }

    let named = [
        ("AT", AT),
        ("TYPE", one.name.as_str()),
        ("DATA", &one.data),
        ("HANDLE", &handle),
        ("FIND", exact.as_str()),
        ("PYTHON:?", &python),
        ("NAMES", &quoted),
    ];

    let places: &[(&str, &str)] = &[
        ("COUNT", &count),
        ("ALL", if one.fields.is_empty() { "" } else { "let all = " }),
        ("ME", &me),
        ("INTO", if one.exact.is_some() { ".map(Into::into)" } else { "" }),
        ("PARTS", &parts),
        ("MADE", &made),
    ];
    out.line(0, "", None);

    // What was filled in has no line on top that only says what the file is for.
    let text = format!("\n\n{}", filled(FIELDS, &named));
    out.line(1, &filled(&text, places), Some(one.span));
}

/// The methods of an enum that `pickle` calls, and how its variants go, each as Rust.
pub fn enum_parts(one: &PyEnum, known: &Known) -> (String, String) {
    let (name, python) = (&one.name, &one.python);
    let (mut outs, mut backs) = (String::new(), String::new());

    for variant in &one.variants {
        let is_inside = |at: usize| variant.is_inside[at];
        let of = format!("{python}.{}", variant.python);
        let (parts, made) =
            ways(&of, &variant.fields, is_inside, known, |field| field.name.clone());

        let what = said(variant);

        let held = variant.fields.iter().map(|field| field.name.as_str());
        let held = held.collect::<Vec<_>>().join(", ");
        let count = variant.fields.len();
        let all = if count == 0 { "" } else { "let all = " };

        outs += &format!(
            "super::{name}::{} {{ {held} }} => from.all({what:?}, [{parts}]),\n",
            variant.name
        );
        backs += &format!(
            "{what:?} => {{\n    {all}pickled::sized(parts, {count})?;\n    \
             super::{name}::{} {{ {made} }}\n}}\n",
            variant.name
        );
    }

    let uses = match outs.contains("pickled::") {
        true => format!("use {AT} as pickled;\n        "),
        false => String::new(),
    };
    let places = [("AT", AT), ("ENUM", name), ("PYTHON", python), ("USES", &uses)];
    let (methods, variants) = (filled(ENUM, &places), filled(VARIANTS, &places));
    (methods, variants.replace("{OUT}", &outs).replace("{BACK}", &backs))
}

/// The fields of something as `pickle` gets them, and as they come back.
fn ways(
    of: &str,
    fields: &[PyParam],
    is_inside: impl Fn(usize) -> bool,
    known: &Known,
    place: impl Fn(&PyParam) -> String,
) -> (String, String) {
    let (mut parts, mut made) = (Vec::new(), Vec::new());
    for (at, field) in fields.iter().enumerate() {
        let (name, ty) = (&field.name, &field.ty);

        if let Some(missing) = known.missing(ty) {
            let what = held(missing);
            let refused = format!("pickled::refused({of:?}, {:?}, {what:?})", field.python());
            parts.push(refused.clone());
            made.push(format!("{name}: {refused}?"));
            continue;
        }

        // A value of the same enum stands behind a box.
        let (value, given) = (place(field), format!("&all.get_item({at})?"));
        let is_own = matches!(ty, Type::Own(_));
        let (value, end) = match is_inside(at) {
            true => (format!("&**({value})"), ".map(Box::new)?"),
            false => (value, "?"),
        };

        parts.push(known.out(ty, &value, is_own));
        made.push(format!("{name}: {}{end}", known.back(ty, &given, is_own)));
    }
    (parts.join(", "), made.join(", "))
}

/// What a type is called for somebody who reads why it cannot go.
fn held(ty: &Type) -> String {
    match ty {
        Type::Class(..) | Type::Enum(_) => format!("a `{ty}`, which Python does not have"),
        Type::Function(_) => "a function".to_owned(),
        ty => format!("a `{ty}`"),
    }
}

/// The names of fields, which say whether what comes back is for this version of the program.
fn names(fields: &[PyParam]) -> String {
    fields.iter().map(PyParam::python).collect::<Vec<_>>().join(", ")
}

/// A variant with the names of its parts.
fn said(variant: &PyVariant) -> String {
    match variant.fields.is_empty() {
        true => variant.python.clone(),
        false => format!("{}({})", variant.python, names(&variant.fields)),
    }
}
