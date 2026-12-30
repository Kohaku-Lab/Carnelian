//! Enums: a class for all of its values, and one below it for each variant.

use crate::backend::python::classes::{class_attrs, shared};
use crate::backend::python::functions::{self, function, given, signature};
use crate::backend::python::template::{deeper, filled};
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{PyEnum, PyVariant};

/// What the class of every enum has.
const EVERY: &str = include_str!("sources/enums/every.rs");
/// Common methods of an enum with thread-local handles.
const LOCAL: &str = include_str!("sources/enums/local.rs");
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
pub fn enumeration(out: &mut Rust, one: &PyEnum) {
    let (origin, name) = (Some(one.span), &one.name);

    // The class that holds a value.
    out.line(0, "", None);
    doc(out, 1, "///", &one.doc, origin);
    let mark = format!("#[pyo3::pyclass(name = {:?}, subclass, frozen)]", one.python);
    out.line(1, &mark, origin);
    let field = if one.local {
        format!("value: owner::Local<super::{name}>")
    } else {
        format!("pub(crate) value: super::{name}")
    };
    let holder = format!("pub struct {name} {{\n    {field},\n}}\n");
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
    let methods = if one.local { LOCAL } else { EVERY };
    out.line(2, &filled(methods, &[("SHOWN", &deeper(&shown(one), 2))]), origin);
    if one.is_key {
        out.line(0, "", None);
        out.line(2, &hash(one), origin);
    }
    out.line(1, "}", origin);

    // The classes below it, and how all of them go over.
    one.variants.iter().for_each(|variant| below(out, one, variant));
    out.line(0, "", None);
    let text = if one.local {
        let arms = deeper(&ways(one), 1);
        let make = format!("let base = pyo3::PyClassInitializer::from({name}::wrap(self.clone()));\nmatch self {{\n{arms}\n}}");
        shared(name, &one.python, &make)
    } else {
        filled(OVER, &[("ENUM", name), ("WAYS", &deeper(&ways(one), 3))])
    };
    out.line(1, &text, origin);
}

/// How Python gets a hash when the value might belong to another thread.
fn hash(one: &PyEnum) -> String {
    let finish = "std::hash::Hasher::finish(&hasher)";
    let (ty, value, result) = if one.local {
        ("pyo3::PyResult<u64>", "self.handle()?", format!("Ok({finish})"))
    } else {
        ("u64", "&self.value", finish.to_owned())
    };
    filled(HASH, &[("RETURN", ty), ("VALUE", value), ("RESULT", &result)])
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
    let result = "pyo3::PyClassInitializer<Self>";
    let make = "pyo3::PyClassInitializer::from({BASE}).add_subclass(Self)";
    let maybe = |value: &str, wrap: &str| {
        if prepare.is_empty() {
            value.to_owned()
        } else {
            wrap.replace("{}", value)
        }
    };

    let names = variant.fields.iter().map(|field| format!("{:?}, ", field.python()));
    let names: String = names.collect();
    let types = "&'static str, ".repeat(variant.fields.len());

    let lines: String = prepare.iter().map(|line| format!("{line}\n        ")).collect();
    let constructor = [
        ("RESULT", maybe(result, "pyo3::PyResult<{}>")),
        ("PREPARE", lines),
        ("MAKE", maybe(make, "Ok({})")),
    ];
    let mut template = BELOW.to_owned();
    for (key, replacement) in constructor {
        template = template.replace(&format!("{{{key}}}"), &replacement);
    }

    let places: &[(&str, &str)] = &[
        ("BASE", if one.local { "{ENUM}::wrap(value)" } else { "{ENUM} { value }" }),
        ("CLASS", class),
        ("ENUM", one.name.as_str()),
        ("VARIANT", variant.name.as_str()),
        ("SIGNATURE", &signature(&variant.fields, None)),
        ("PARAMS", &params),
        ("VALUES", &values.collect::<Vec<String>>().join(", ")),
        ("TYPES", types.trim_end()),
        ("NAMES", names.trim_end()),
        ("FIELDS", &getters(one, variant)),
    ];

    filled(&template, places)
}

/// The getters supplied by a variant's Python class.
fn getters(one: &PyEnum, variant: &PyVariant) -> String {
    let read = if one.local { "itself.as_super().handle()?" } else { "&itself.as_super().value" };
    let fields = variant.fields.iter().map(|field| {
        let get = functions::property(field, &format!("(*{})", field.name));
        let places = [
            ("GET", get.as_str()),
            ("READ", read),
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
