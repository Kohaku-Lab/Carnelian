//! The module `python` at the end of a file.

use crate::backend::python::classes::class;
use crate::backend::python::conversions;
use crate::backend::python::enums::{class_of, enumeration};
use crate::backend::python::errors::{errors, filler};
use crate::backend::python::functions::{function, needed};
use crate::backend::python::handed;
use crate::backend::python::pickling::Known;
use crate::backend::python::template::{body, filled};
use crate::backend::rust::Rust;
use crate::form::rust::{Binding, PyEnum, PyNear};

/// The table and the paths to each potentially repeated container.
const OBJECTS: [&str; 3] = [
    include_str!("sources/containers/objects.rs"),
    include_str!("sources/containers/routes.rs"),
    include_str!("sources/containers/parts.rs"),
];

/// How a type of another file goes over.
const NEAR: &str = include_str!("sources/near/object.rs");
/// How the data of such an object comes over, for a parameter that takes a copy.
const NEAR_DATA: &str = include_str!("sources/near/data.rs");
/// Conversion of a distinct scalar.
const DISTINCT: &str = include_str!("sources/distinct.rs");
/// What every binding needs.
const SUPPORT: &str = include_str!("sources/support.rs");
/// How Python makes an exception.
const MAKING: &str = include_str!("sources/making.rs");
/// What says that a value is a copy, or given twice.
const COPIES: &str = include_str!("sources/copies.rs");

/// Writes what Python may use, as a module with a function `add_to`.
pub fn binding(out: &mut Rust, one: &Binding) {
    let head = "
/// This file in Python: `python::add_to` puts it into an extension module.
#[cfg(feature = \"python\")]
pub mod python {
    #[allow(unused_imports)]
    use crn::ToPython as _;
    #[allow(unused_imports)]
    use pyo3::prelude::*;
";
    out.line(0, head.trim_end(), None);

    let has_places = handed::needed(one);
    if one.has_own_fields || has_places {
        out.line(1, "#[allow(unused_imports)]", None);
        out.line(1, "use carnelian_std::own::At as _;", None);
    }
    for of in &one.uses {
        out.line(1, "#[allow(unused_imports)]", None);
        out.line(1, &format!("use {of} as _;"), None);
    }

    out.line(0, "", None);
    if !one.is_hidden {
        add_to(out, one);
    }

    // What it adds.
    let known = Known::of(one);
    for one in &one.classes {
        class(out, one, &known);
    }
    one.enums.iter().for_each(|one| enumeration(out, one, &known));
    one.near.iter().for_each(|one| near(out, one));
    if has_places {
        handed::values(out, one);
    }

    for name in &one.distinct {
        out.line(0, "", None);
        out.line(1, &filled(DISTINCT, &[("TYPE", name)]), None);
    }
    for one in &one.functions {
        out.line(0, "", None);
        function(out, one, None);
    }
    errors(out, one);

    support(out, one);
    out.line(0, "}", None);
}

/// Writes the helpers used by the binding.
fn support(out: &mut Rust, one: &Binding) {
    out.line(1, "\n/// What every binding needs.\n#[allow(dead_code)]\npub(crate) mod crn {", None);
    out.line(2, body(SUPPORT), None);
    out.line(0, "", None);
    out.line(2, body(COPIES), None);
    out.line(2, body(include_str!("sources/containers/python.rs")), None);

    if !one.errors.is_empty() {
        out.line(0, "", None);
        out.line(2, body(MAKING), None);
    }
    conversions::support(out, one);

    if handed::needed(one) {
        handed::support(out);
    }
    if needed(one) {
        for source in OBJECTS {
            out.line(0, "", None);
            out.line(2, body(source), None);
        }
    }
    out.line(1, "}", None);
}

/// Writes how an enum and its cases are added.
fn add_enum(out: &mut Rust, one: &PyEnum) {
    let base = format!("module.py().get_type::<{}>()", one.name);
    let line = format!("crn::add_type(module, {base}, {:?})?;", one.python);
    out.line(2, &line, Some(one.span));

    for variant in &one.variants {
        let value = match variant.fields.is_empty() {
            true => format!(
                "Some(super::{}::{}.to_python(module.py(), crn::Owns::All)?)",
                one.name, variant.name
            ),
            false => "None".to_owned(),
        };

        let class = format!("module.py().get_type::<{}>()", class_of(one, variant));
        let line = format!("crn::add_variant(&{base}, {class}, {:?}, {value})?;", variant.python);
        out.line(2, &line, Some(variant.span));
    }
}

/// Writes the function that puts everything into an extension module.
fn add_to(out: &mut Rust, one: &Binding) {
    out.line(1, "/// Adds the classes, errors and functions of this file.", None);
    let head =
        "pub fn add_to(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {";
    out.line(1, head, None);
    out.line(2, "carnelian_std::shared::python::own(module.py())?;", None);
    if let Some(capture) = &one.traceback {
        out.line(2, &format!("crn::set_traceback({capture});"), None);
    }

    for class in one.classes.iter().chain(&one.errors) {
        let line = format!(
            "crn::add_type(module, module.py().get_type::<{}>(), {:?})?;",
            class.name, class.python
        );
        out.line(2, &line, Some(class.span));
    }

    for (at, error) in one.errors.iter().enumerate() {
        let class = format!("module.py().get_type::<{}>()", error.name);
        let make = format!("pyo3::wrap_pyfunction!({}, module)?.into_any()", filler(at));
        out.line(2, &format!("crn::makes(&{class}, {make})?;"), Some(error.span));
    }

    one.enums.iter().for_each(|one| add_enum(out, one));

    for function in &one.functions {
        let line = format!(
            "module.add_function(pyo3::wrap_pyfunction!(call_{}, module)?)?;",
            function.name
        );
        out.line(2, &line, Some(function.span));
    }

    out.line(2, "Ok(())", None);
    out.line(1, "}", None);
}

/// Writes how a value of a type of another file goes over: as the binding of that file does it.
fn near(out: &mut Rust, one: &PyNear) {
    if !one.is_error {
        out.line(0, "", None);
        let get = "{BINDING}::crn::FromPython::from_python(given)";
        let text = filled(NEAR, &[("GET", get), ("TYPE", &one.rust), ("BINDING", &one.binding)]);
        out.line(1, &text, None);
    }
    handed::near(out, one);
    if let Some(data) = one.data.as_ref().filter(|_| !one.is_handed) {
        out.line(0, "", None);
        let text = filled(NEAR_DATA, &[("TYPE", data), ("BINDING", &one.binding)]);
        out.line(1, &text, None);
    }
}
