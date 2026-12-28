//! The module `python` at the end of a file.

use crate::backend::python::classes::class;
use crate::backend::python::errors::errors;
use crate::backend::python::functions::function;
use crate::backend::rust::Rust;
use crate::lower::forms::Binding;
use crate::types::Type;

/// What every binding needs.
const SUPPORT: &str = include_str!("sources/support.rs");
/// What one with a dict needs beside it.
const DICTS: &str = include_str!("sources/dicts.rs");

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
    out.line(0, head, None);
    add_to(out, one);

    // What it adds.
    for one in &one.classes {
        class(out, one);
    }
    for one in &one.functions {
        out.line(0, "", None);
        function(out, one, None);
    }
    errors(out, one);

    // What all of these use.
    out.line(1, "\n/// What every binding needs.\n#[allow(dead_code)]\nmod crn {", None);
    out.line(2, body(SUPPORT), None);
    if has_dicts(one) {
        out.line(0, "", None);
        out.line(2, body(DICTS), None);
    }
    out.line(1, "}", None);
    out.line(0, "}", None);
}

/// Writes the function that puts everything into an extension module.
fn add_to(out: &mut Rust, one: &Binding) {
    out.line(1, "/// Adds the classes, errors and functions of this file.", None);
    let head =
        "pub fn add_to(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {";
    out.line(1, head, None);

    for class in one.classes.iter().chain(&one.errors) {
        let line = format!(
            "crn::add_type(module, module.py().get_type::<{}>(), {:?})?;",
            class.name, class.python
        );
        out.line(2, &line, Some(class.span));
    }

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

/// The Rust of a source without the line that says what the file is for.
fn body(source: &str) -> &str {
    source.split_once("\n\n").map_or(source, |(_, body)| body).trim_end()
}

/// Whether a dict goes over to Python or comes from there.
fn has_dicts(one: &Binding) -> bool {
    let fields = one.classes.iter().chain(&one.errors).flat_map(|class| &class.fields);
    let params = one.all_functions().flat_map(|function| &function.params);
    let gives = one.all_functions().map(|function| &function.gives);

    let mut all = fields.chain(params).map(|param| &param.ty).chain(gives);
    all.any(has_dict)
}

/// Whether a type has a dict in it.
fn has_dict(ty: &Type) -> bool {
    match ty {
        Type::List(item) | Type::Maybe(item) => has_dict(item),
        Type::Dict(..) => true,
        _ => false,
    }
}
