//! Enums: a class for all of its values, and one below it for each variant.

use crate::backend::python::classes::class_attrs;
use crate::backend::python::depth::depth;
use crate::backend::python::functions::{self, function, given, signature};
use crate::backend::python::pickling::{self, Known};
use crate::backend::python::template::{body, deeper, filled};
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{PyEnum, PyVariant};
use crate::layout::{allow_names, allow_type};

/// What the class of every enum has.
const EVERY: &str = include_str!("sources/enums/every.rs");
/// The hash of one that can be a key.
const HASH: &str = include_str!("sources/enums/hash.rs");
/// The class for a variant that holds something.
const BELOW: &str = include_str!("sources/enums/below.rs");
/// How Python reads what a variant holds.
const FIELD: &str = include_str!("sources/enums/field.rs");
/// How a value goes over.
const OVER: &str = include_str!("sources/enums/over.rs");
/// How a variant that holds nothing goes over.
const ONLY: &str = include_str!("sources/enums/only.rs");

/// Writes an enum with its variants and methods, and how its values go over. They never change.
pub fn enumeration(out: &mut Rust, one: &PyEnum, known: &Known) {
    let (origin, name) = (Some(one.span), &one.name);

    // The class that holds a value.
    out.line(0, "", None);
    doc(out, 1, "///", &one.doc, origin);
    let mark = format!("#[pyo3::pyclass(name = {:?}, subclass, frozen)]", one.python);
    out.line(1, &mark, origin);
    let field = format!("pub(crate) value: super::{name}");
    let allow = allow_type(name);
    let holder = format!("{allow}pub struct {name} {{\n    {field},\n}}\n");
    out.line(1, &holder, origin);

    // Its methods in Python.
    out.line(1, &format!("#[pyo3::pymethods]\nimpl {name} {{"), origin);
    class_attrs(out, &one.consts);
    if !one.consts.is_empty() {
        out.line(0, "", None);
    }

    for method in &one.methods {
        function(out, method, Some(name));
        out.line(0, "", None);
    }
    out.line(2, &filled(EVERY, &[("SHOWN", &deeper(&shown(one), 2))]), origin);
    if one.is_key {
        out.line(0, "", None);
        out.line(2, body(HASH), origin);
    }

    let (methods, variants) = pickling::enum_parts(one, known);
    out.line(0, "", None);
    out.line(2, &methods, origin);
    out.line(1, "}", origin);
    out.line(0, "", None);
    out.line(1, &variants, origin);
    if one.is_deep {
        out.line(0, "", None);
        out.line(1, &depth(one, known), origin);
    }

    // The classes below it, and how all of them go over.
    one.variants.iter().for_each(|variant| below(out, one, variant));
    out.line(0, "", None);
    let check = match one.is_deep {
        true => format!("{name}::crn_shallow(self)?;\n        "),
        false => String::new(),
    };
    let places = [("CHECK", check.as_str()), ("ENUM", name), ("WAYS", &deeper(&ways(one), 3))];
    let text = filled(OVER, &places);
    out.line(1, &text, origin);
}

/// The Rust name of the class for a variant.
pub fn class_of(one: &PyEnum, variant: &PyVariant) -> String {
    format!("{}_{}", one.name, variant.name)
}

/// How each variant is written as text, as parts of a `match`.
fn shown(one: &PyEnum) -> String {
    let ways = one.variants.iter().map(|variant| {
        let head = format!("super::{}::{}", one.name, variant.name);
        let written = format!("{}.{}", one.python, variant.python);
        if variant.fields.is_empty() {
            return format!("{head} => Ok({written:?}.to_owned()),");
        }

        let names: Vec<&str> = variant.fields.iter().map(|field| field.name.as_str()).collect();
        let fields = variant.fields.iter().map(|field| {
            format!("({:?}, {}.to_python(py, crn::Owns::Nothing)?)", field.python(), field.name)
        });
        let (names, fields) = (names.join(", "), fields.collect::<Vec<String>>().join(", "));
        format!("{head} {{ {names} }} => crn::shown(py, {written:?}, [{fields}]),")
    });
    ways.collect::<Vec<String>>().join("\n")
}

/// Writes the class for a variant, with what it holds.
fn below(out: &mut Rust, one: &PyEnum, variant: &PyVariant) {
    let origin = Some(variant.span);
    let class = class_of(one, variant);

    out.line(1, "\n#[allow(non_camel_case_types)]", origin);
    let named = format!("name = {:?}, extends = {}, frozen", variant.python, one.name);
    out.line(1, &format!("#[pyo3::pyclass({named})]\npub struct {class};"), origin);
    if variant.fields.is_empty() {
        return;
    }

    out.line(0, "", None);
    out.line(1, &initializer(one, variant, &class), origin);
}

/// The initializer and field getters of a nonempty variant.
fn initializer(one: &PyEnum, variant: &PyVariant, class: &str) -> String {
    let values = variant.fields.iter().zip(&variant.is_inside).map(|(field, is_inside)| {
        let value = given(field);
        let value = if *is_inside { format!("Box::new({value})") } else { value };
        format!("{}: {value}", field.name)
    });

    let (params, prepare) = functions::fields(&variant.fields);
    let can_fail = one.is_deep || !prepare.is_empty();
    let result = "pyo3::PyClassInitializer<Self>";
    let make = "pyo3::PyClassInitializer::from({ENUM} { value }).add_subclass(Self)";
    let check = if one.is_deep { "{ENUM}::crn_shallow(&value)?;\n        " } else { "" };
    let maybe = |value: &str, wrap: &str| {
        if can_fail {
            wrap.replace("{}", value)
        } else {
            value.to_owned()
        }
    };

    let names = variant.fields.iter().map(|field| format!("{:?}", field.python()));
    let names = names.collect::<Vec<_>>().join(", ");

    let lines: String = prepare.iter().map(|line| format!("{line}\n        ")).collect();
    let constructor = [
        ("RESULT", maybe(result, "pyo3::PyResult<{}>")),
        ("PREPARE", lines),
        ("CHECK", check.to_owned()),
        ("MAKE", maybe(make, "Ok({})")),
    ];
    let mut template = BELOW.to_owned();
    for (key, replacement) in constructor {
        template = template.replace(&format!("{{{key}}}"), &replacement);
    }

    let places: &[(&str, &str)] = &[
        ("CLASS", class),
        ("ENUM", one.name.as_str()),
        ("VARIANT", variant.name.as_str()),
        ("SIGNATURE", &signature(&variant.fields, None)),
        ("ALLOW", allow_names(variant.fields.iter().map(|field| field.name.as_str()))),
        ("PARAMS", &params),
        ("VALUES", &values.collect::<Vec<String>>().join(", ")),
        ("NAMES", &names),
        ("FIELDS", &getters(one, variant)),
    ];

    filled(&template, places)
}

/// The getters supplied by a variant's Python class.
fn getters(one: &PyEnum, variant: &PyVariant) -> String {
    let fields = variant.fields.iter().map(|field| {
        let get = functions::property(field, &format!("(*{})", field.name));
        let places = [
            ("GET", get.as_str()),
            ("PYTHON", field.python()),
            ("FIELD", field.name.as_str()),
            ("ENUM", one.name.as_str()),
            ("VARIANT", variant.name.as_str()),
        ];

        format!("\n{}", deeper(&filled(FIELD, &places), 1))
    });
    fields.collect::<Vec<String>>().join("\n")
}

/// How each variant goes over to Python, as parts of a `match`.
fn ways(one: &PyEnum) -> String {
    let ways = one.variants.iter().map(|variant| {
        let (name, class) = (&variant.name, class_of(one, variant));
        match variant.fields.is_empty() {
            true => filled(ONLY, &[("VARIANT", name), ("CLASS", &class)]),
            false => format!(
                "Self::{name} {{ .. }} => {{\n    \
                 Ok(pyo3::Py::new(py, base.add_subclass({class}))?.into_any())\n}}"
            ),
        }
    });
    ways.collect::<Vec<String>>().join("\n")
}
