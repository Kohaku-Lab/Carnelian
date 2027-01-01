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
    if is_raised || !one.errors.is_empty() || one.known_errors.is_asked {
        raised(out, one);
    }
    if one.known_errors.is_asked {
        known(out, one);
    }
}

/// Writes the function that gives the exception for an error, and what finds out which error it is. The text of an
/// error may be made by lines of a program. Where these stop, that is the exception, and the one around it stays.
fn raised(out: &mut Rust, one: &Binding) {
    let (given, takes, history) = match one.contexts {
        true => ("py, error, cause, history", ", history: bool", "history"),
        false => ("py, error, cause", "", "_"),
    };

    let head = "
/// An error as Python raises it, with what caused it.
#[allow(dead_code)]
pub(crate) fn raised(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static)) -> pyo3::PyErr {
    __caused(py, error, None, true)
}";
    out.line(1, head, None);

    let inner = format!(
        "
/// The same with the exception of its cause, where another file knows that, and with the errors before it or without.
#[allow(dead_code)]
pub(crate) fn __caused(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static), cause: Option<pyo3::PyErr>, {history}: bool) -> pyo3::PyErr {{
    /// The exception for an error whose text does not stop.
    fn __exception(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static), cause: Option<pyo3::PyErr>{takes}) -> pyo3::PyErr {{"
    );
    out.line(1, &inner, None);

    one.errors.iter().filter(|error| error.is_open_error).for_each(|error| below(out, error));
    imported(out, one);

    // One of several is looked at by itself.
    one.all_functions().for_each(|function| several(out, function));
    asks(out, one);

    out.line(2, "let made =", None);
    kinds(out, one);
    if one.contexts {
        out.line(2, "if history {", None);
        earlier(out, one);
        out.line(2, "}", None);
    }
    let end = "
made.set_cause(py, cause.or_else(|| error.source().map(|cause| raised(py, cause))));
made";
    out.line(2, end, None);
    out.line(2, "}", None);

    out.line(2, &made(given), None);
    out.line(1, "}", None);
}

/// What makes the exception for an error, or the one for a stop in its text.
fn made(given: &str) -> String {
    format!("crn::run(|| __exception({given})).unwrap_or_else(|stop| stop)")
}

/// Writes the exception for each kind of error: those of the program, those of the language, and any other. Only one
/// of them asks for the text.
fn kinds(out: &mut Rust, one: &Binding) {
    let mut start = "";
    if one.reads_numbers {
        out.line(2, "if error.is::<super::crn::ParseError>() {", None);
        out.line(3, "pyo3::exceptions::PyValueError::new_err(error.to_string())", None);
        start = "} else ";
    }

    for (error, exception) in &one.library_errors {
        own(out, error, &format!("pyo3::exceptions::Py{exception}"), start);
        start = "} else ";
    }
    for error in &one.errors {
        own(out, error, &error.name, start);
        start = "} else ";
    }

    if start.is_empty() {
        return out.line(2, "crn::other(error);", None);
    }
    out.line(2, "} else {", None);
    out.line(3, "crn::other(error)", None);
    out.line(2, "};", None);
}

/// Whether an error is one that this file knows by itself, as Rust asks that.
fn is_known(one: &Binding) -> Option<String> {
    let own = one.errors.iter().map(|error| &error.name);
    let library = one.library_errors.iter().map(|(error, _)| &error.name);
    let parse = one.reads_numbers.then(|| "crn::ParseError".to_owned());

    let all = own.chain(library).chain(&parse);
    let all: Vec<String> = all.map(|name| format!("error.is::<super::{name}>()")).collect();
    (!all.is_empty()).then(|| all.join(" || "))
}

/// Writes the function that others ask for the exception of an error. It takes the same in every file, as each may be
/// made by itself.
fn known(out: &mut Rust, one: &Binding) {
    let (history, made) = match one.contexts {
        true => ("history", "__caused(py, error, None, history)"),
        false => ("_", "raised(py, error)"),
    };
    let head = format!(
        "
/// The exception for an error that this file knows.
#[allow(dead_code)]
pub(crate) fn __known(py: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static), {history}: bool) -> Option<pyo3::PyErr> {{"
    );
    out.line(1, &head, None);

    let is_known = is_known(one).unwrap_or_else(|| "false".to_owned());
    out.line(2, &format!("let is_known = {is_known};"), None);
    out.line(2, &format!("is_known.then(|| {made})"), None);
    out.line(1, "}", None);
}

/// What asks the other files for the exception of an error, one after the other.
fn others(one: &Binding, given: &str) -> Option<String> {
    let all = one.known_errors.others.iter().map(|other| format!("{other}::__known({given})"));
    all.reduce(|all, one| format!("{all}\n            .or_else(|| {one})"))
}

/// Writes how the other files are asked for an error that this one does not know.
fn asks(out: &mut Rust, one: &Binding) {
    let given = if one.contexts { "py, error, history" } else { "py, error, true" };
    let Some(all) = others(one, given) else { return };

    // Who is asked gives only what it knows, so nobody asks back.
    let deep = match is_known(one) {
        Some(is_known) => {
            out.line(2, &format!("if !({is_known}) {{"), None);
            3
        }
        None => 2,
    };
    out.line(deep, &format!("if let Some(made) = {all} {{"), None);
    out.line(deep + 1, "return made;", None);
    out.line(deep, "}", None);

    if deep == 3 {
        out.line(2, "}", None);
    }
}

/// Writes how an error in the place of one above it becomes its own exception, and never that of the one above.
fn below(out: &mut Rust, error: &PyClass) {
    let origin = Some(error.span);
    let name = &error.name;
    out.line(2, &format!("if let Some(own) = error.downcast_ref::<super::{name}>() {{"), origin);
    out.line(3, "if let Some(one) = own.__whole() {", origin);
    let wrong = format!("\"cannot export {{}} as {}: {{}}\", one.__name(), one", error.python);
    let wrong = format!("pyo3::exceptions::PyTypeError::new_err(format!({wrong}))");

    out.line(4, &format!("let made = one.__raised(py).unwrap_or_else(|| {wrong});"), origin);
    out.line(4, "if let Some(cause) = cause {", origin);
    out.line(5, "made.set_cause(py, Some(cause));", origin);
    out.line(4, "}", origin);
    out.line(4, "return made;", origin);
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
    let inner = MADE;
    let next = inner.value(py);
    if link.setattr(\"__context__\", next).is_err() { break; }
    link = next.clone();
}";
    out.line(2, &text.replace("MADE", "__caused(py, item, None, false)"), None);
}

/// A foreign exception belongs to its defining file, but its cause may come from here, or from who is asked here.
fn imported(out: &mut Rust, one: &Binding) {
    let own = is_known(one).map(|own| format!("({own}).then(|| raised(py, error))"));
    let found = match (own, others(one, "py, error, true")) {
        (Some(own), Some(others)) => Some(format!("{own}\n            .or_else(|| {others})")),
        (own, others) => own.or(others),
    };

    // Who walks through the errors before one asks for each without those before it.
    let history = if one.contexts { "history" } else { "true" };
    for error in one.near.iter().filter(|error| error.is_error) {
        out.line(2, &format!("if error.is::<{}>() {{", error.rust), None);
        if let Some(found) = &found {
            let cause = format!("let cause = error.source().and_then(|error| {found});");
            out.line(3, &cause, None);

            let made = format!("return {}::__caused(py, error, cause, {history});", error.binding);
            out.line(3, &made, None);
        } else {
            let made = format!("return {}::__caused(py, error, None, {history});", error.binding);
            out.line(3, &made, None);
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
        let line = format!("super::{ty}::{error}(error) => __caused(py, error, cause, true),");
        out.line(4, &line, origin);
    }
    out.line(3, "};", origin);
    out.line(2, "}", origin);
}

/// Writes how an error of the program becomes its exception, with its fields. `start` ends the kind before it.
fn own(out: &mut Rust, error: &PyClass, exception: &str, start: &str) {
    let origin = Some(error.span);
    let name = &error.name;
    let is_used = error.fields.iter().any(|field| field.is_public);

    let own = if is_used { "own" } else { "_" };
    let line = format!("{start}if let Some({own}) = error.downcast_ref::<super::{name}>() {{");
    out.line(2, &line, origin);
    let made = format!("{exception}::new_err(error.to_string())");
    if !is_used {
        return out.line(3, &made, origin);
    }

    out.line(3, &format!("let made = {made};"), origin);
    for field in error.fields.iter().filter(|field| field.is_public) {
        let value = format!("own.{}.to_python(py, crn::Owns::Nothing)", field.name);
        out.line(3, &format!("crn::holds(py, &made, {:?}, {value});", field.python()), origin);
    }
    out.line(3, "made", origin);
}
