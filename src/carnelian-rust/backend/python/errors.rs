//! Errors: what Rust gives becomes an exception, with what caused it.

use crate::backend::rust::Rust;
use crate::form::rust::{Binding, PyClass, PyFunction};

/// Writes the exceptions, and how an error becomes one.
pub fn errors(out: &mut Rust, one: &Binding) {
    for error in &one.errors {
        let doc = error.doc.as_ref().map_or(String::new(), |text| format!(", {text:?}"));
        let base = error.base.as_ref();
        let base = base.map_or("pyo3::exceptions::PyException", |(path, _)| path);
        // PyO3 declares `new_err<A>` inside the macro. Keep that parameter distinct from the exception.
        let name = if error.name == "A" { "__A" } else { &error.name };
        let made = format!("\npyo3::create_exception!(python, {name}, {base}{doc});");
        out.line(1, &made, Some(error.span));
        if name != error.name {
            out.line(1, &format!("pub use {name} as {};", error.name), Some(error.span));
        }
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
    if one.contexts {
        out.line(2, "exception(py, error, true)", None);
        out.line(1, "}\nfn exception(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static), history: bool) -> pyo3::PyErr {", None);
    }

    one.errors.iter().filter(|error| error.is_open_error).for_each(|error| below(out, error));
    imported(out, one);

    // One of several is looked at by itself.
    one.all_functions().for_each(|function| several(out, function));

    // The errors of the program, and those of the language.
    let converts = one.reads_numbers || !one.errors.is_empty() || !one.library_errors.is_empty();
    let mutable = if converts { "mut " } else { "" };
    out.line(2, &format!("let {mutable}made = crn::other(error);"), None);
    if one.reads_numbers {
        out.line(2, "if error.is::<super::crn::ParseError>() {", None);
        out.line(3, "made = pyo3::exceptions::PyValueError::new_err(error.to_string());", None);
        out.line(2, "}", None);
    }

    for (error, exception) in &one.library_errors {
        own(out, error, &format!("pyo3::exceptions::Py{exception}"));
    }
    one.errors.iter().for_each(|error| own(out, error, &error.name));

    if one.contexts {
        out.line(2, "if history {", None);
        earlier(out, one);
        out.line(2, "}", None);
    }
    let end = "
made.set_cause(py, error.source().map(|cause| raised(py, cause)));
made";
    out.line(2, end, None);
    out.line(1, "}", None);
}

/// Writes how an error in the place of one above it becomes its own exception, and never that of the one above.
fn below(out: &mut Rust, error: &PyClass) {
    let origin = Some(error.span);
    let name = &error.name;
    out.line(2, &format!("if let Some(own) = error.downcast_ref::<super::{name}>() {{"), origin);
    out.line(3, "if let Some(one) = own.__whole() {", origin);
    let wrong = format!("\"cannot export {{}} as {}: {{}}\", one.__name(), one", error.python);
    let wrong = format!("pyo3::exceptions::PyTypeError::new_err(format!({wrong}))");
    out.line(4, &format!("return one.__raised(py).unwrap_or_else(|| {wrong});"), origin);
    out.line(3, "}", origin);
    out.line(2, "}", origin);
}

/// Writes how the errors before one become its `__context__` in Python.
fn earlier(out: &mut Rust, one: &Binding) {
    out.line(2, "let mut previous: Vec<&(dyn std::error::Error + 'static)> = Vec::new();", None);
    let own = one.errors.iter().map(|error| error.name.as_str());
    let standard = one.library_errors.iter().map(|(error, _)| error.name.as_str());
    let parse = (one.reads_numbers && one.parse_history).then_some("crn::ParseError");
    for name in own.chain(standard).chain(parse) {
        let line = format!("if let Some(value) = error.downcast_ref::<super::{name}>() {{ previous.extend(value.contexts()); }}");
        out.line(2, &line, None);
    }

    let text = "if let Some(io) = error.downcast_ref::<std::io::Error>() {
    previous.extend(super::Contexts::contexts(io));
}
let mut link = made.value(py).clone();
for item in previous {
    let inner = exception(py, item, false);
    let next = inner.value(py);
    if link.setattr(\"__context__\", next).is_err() { break; }
    link = next.clone();
}";
    out.line(2, text, None);
}

/// A foreign exception belongs to its defining file, but its cause may come from here.
fn imported(out: &mut Rust, one: &Binding) {
    let local = one.library_errors.iter().map(|(ty, _)| format!("e.is::<super::{}>()", ty.name));
    let local = local.collect::<Vec<_>>().join(" || ");
    for error in one.near.iter().filter(|error| error.is_error) {
        out.line(2, &format!("if error.is::<{}>() {{", error.rust), None);
        let call = format!("{}::raised(py, error)", error.binding);

        if local.is_empty() {
            out.line(3, &format!("return {call};"), None);
        } else {
            out.line(3, &format!("let made = {call};"), None);
            let filter = format!("if let Some(cause) = error.source().filter(|e| {local}) {{");
            out.line(3, &filter, None);
            out.line(4, "made.set_cause(py, Some(raised(py, cause)));", None);
            out.line(3, "}", None);
            out.line(3, "return made;", None);
        }
        out.line(2, "}", None);
    }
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
fn own(out: &mut Rust, error: &PyClass, exception: &str) {
    let origin = Some(error.span);
    let name = &error.name;
    let is_used = error.fields.iter().any(|field| field.is_public);

    let own = if is_used { "own" } else { "_" };
    let line = format!("if let Some({own}) = error.downcast_ref::<super::{name}>() {{");
    out.line(2, &line, origin);
    out.line(3, &format!("made = {exception}::new_err(error.to_string());"), origin);

    for field in error.fields.iter().filter(|field| field.is_public) {
        let value = format!("own.{}.to_python(py, crn::Owns::Nothing)", field.name);
        out.line(3, &format!("crn::holds(py, &made, {:?}, {value});", field.python()), origin);
    }
    out.line(2, "}", origin);
}
