//! Errors: what Rust gives becomes an exception, with what caused it.

use crate::backend::rust::Rust;
use crate::lower::forms::{Binding, PyClass, PyFunction};

/// Writes the exceptions, and how an error becomes one.
pub fn errors(out: &mut Rust, one: &Binding) {
    for error in &one.errors {
        let doc = error.doc.as_ref().map_or(String::new(), |text| format!(", {text:?}"));
        let made = format!(
            "\npyo3::create_exception!(python, {}, pyo3::exceptions::PyException{doc});",
            error.name
        );
        out.line(1, &made, Some(error.span));
    }

    let is_raised = one.all_functions().any(|function| !function.raises.is_empty());
    if is_raised || !one.errors.is_empty() {
        raised(out, one);
    }
}

/// Writes the function that finds out which error it is.
fn raised(out: &mut Rust, one: &Binding) {
    let head = "
/// An error as Python raises it, with what caused it.
#[allow(dead_code)]
pub(crate) fn raised(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static)) -> pyo3::PyErr {";
    out.line(1, head, None);

    // The file that an error is from knows it best.
    for error in one.near.iter().filter(|error| error.is_error) {
        out.line(2, &format!("if error.is::<{}>() {{", error.rust), None);
        out.line(3, &format!("return {}::raised(py, error);", error.binding), None);
        out.line(2, "}", None);
    }

    // One of several is looked at by itself.
    one.all_functions().for_each(|function| several(out, function));

    // The errors of the program, and those of the language.
    let mutable = if one.reads_numbers || !one.errors.is_empty() { "mut " } else { "" };
    out.line(2, &format!("let {mutable}made = crn::other(error);"), None);
    if one.reads_numbers {
        out.line(2, "if error.is::<super::crn::ParseError>() {", None);
        out.line(3, "made = pyo3::exceptions::PyValueError::new_err(error.to_string());", None);
        out.line(2, "}", None);
    }
    one.errors.iter().for_each(|error| own(out, error));

    let end = "
made.set_cause(py, error.source().map(|cause| raised(py, cause)));
made";
    out.line(2, end, None);
    out.line(1, "}", None);
}

/// Writes how the type for the errors of a function gives the one that it is.
fn several(out: &mut Rust, function: &PyFunction) {
    let Some(ty) = &function.raises_as else { return };
    let origin = Some(function.span);

    out.line(2, &format!("if let Some(error) = error.downcast_ref::<super::{ty}>() {{"), origin);
    out.line(3, "return match error {", origin);
    for error in &function.raises {
        let line = format!("super::{ty}::{error}(error) => raised(py, error),");
        out.line(4, &line, origin);
    }
    out.line(3, "};", origin);
    out.line(2, "}", origin);
}

/// Writes how an error of the program becomes its exception, with its fields.
fn own(out: &mut Rust, error: &PyClass) {
    let origin = Some(error.span);
    let name = &error.name;
    let is_used = error.fields.iter().any(|field| field.is_public);

    let own = if is_used { "own" } else { "_" };
    let line = format!("if let Some({own}) = error.downcast_ref::<super::{name}>() {{");
    out.line(2, &line, origin);
    out.line(3, &format!("made = {name}::new_err(error.to_string());"), origin);

    for field in error.fields.iter().filter(|field| field.is_public) {
        let value = format!("own.{}.to_python(py, crn::Owns::Nothing)", field.name);
        out.line(3, &format!("crn::holds(py, &made, {:?}, {value});", field.python()), origin);
    }
    out.line(2, "}", origin);
}
