//! Which exception an error is. Its causes are found one after the other, so that a long chain takes no more stack.

use std::collections::BTreeMap;

use crate::backend::python::errors::making::holds;
use crate::backend::rust::Rust;
use crate::form::rust::{Binding, PyClass, PyFunction};

/// What a file has for an error that it knows by itself.
const KNOWN: &str = "
/// The exception for an error that this file knows, without what caused it. Lines of a program may make its text.
#[allow(dead_code)]
pub(crate) fn __known(py: pyo3::Python<'_>, error: ERROR, history: bool) -> Option<pyo3::PyErr> {
    if !(IS_KNOWN) { return None; }
    Some(crn::made(|| __exception(py, error, history)))
}
/// The same for the one that stands in the place of an error above it.
#[allow(dead_code)]
pub(crate) fn raised(py: pyo3::Python<'_>, error: ERROR, history: bool) -> pyo3::PyErr {
    __known(py, error, history).unwrap_or_else(|| crn::made(|| crn::other(error)))
}";

/// What looks for the exceptions of an error and of what caused it.
const ALL: &str = "
/// An error as Python raises it, with what caused it, and with the errors before it or without.
#[allow(dead_code)]
pub(crate) fn __raised(py: pyo3::Python<'_>, error: ERROR, history: bool) -> pyo3::PyErr {
    SEVERALlet mut chain = vec![error];
    while let Some(cause) = chain[chain.len() - 1].source() { chain.push(cause); }

    let mut made = Vec::with_capacity(chain.len());
    while made.len() < chain.len() {
        __found(py, &chain, &mut made, history);
        if let Some(error) = chain.get(made.len()) { made.push(crn::made(|| crn::other(*error))); }
    }

    OPENcrn::caused(py, made)
}
/// Goes on with a chain of errors, as far as this file finds them.
#[allow(dead_code)]
pub(crate) fn __found(py: pyo3::Python<'_>, chain: &[ERROR], made: &mut Vec<pyo3::PyErr>, history: bool) {
    while let Some(error) = chain.get(made.len()) {
        let error = carnelian_std::shared::python::held(*error);
        let before = made.len();
        let history = history || before > 0;
        NEARlet Some(one) = FOUND else { return };
        made.push(one);
    }
}";

/// What an open error got while something closed comes before what it holds had already.
const OPEN: &str =
    "for (at, error) in chain.iter().enumerate().filter(|(at, _)| history || *at > 0) {
        let earlier = carnelian_std::shared::python::earlier(*error);
        crn::after(py, &made[at], earlier, |item| __raised(py, item, false));
    }

    ";

/// Writes the functions that give the exception for an error. Where the text of one stops, that is its exception, and
/// the one around it stays.
pub fn raised(out: &mut Rust, one: &Binding) {
    let error = "&(dyn std::error::Error + 'static)";
    let known = KNOWN.replace("ERROR", error).replace("IS_KNOWN", &is_known(one));
    out.line(1, &known, None);
    exception(out, one);

    let others =
        one.known_errors.others.iter().map(|other| {
            format!("\n            .or_else(|| {other}::__known(py, error, history))")
        });
    let found = format!("__known(py, error, history){}", others.collect::<String>());

    let all = ALL.replace("ERROR", error).replace("FOUND", &found);
    let several: Vec<String> = one.all_functions().filter_map(several).collect();
    let all = all.replace("SEVERAL", &step(&several, 1));
    let all = all.replace("OPEN", if one.contexts { OPEN } else { "" });
    out.line(1, &all.replace("NEAR", &step(&near(one), 2)), None);
}

/// Lines that are a step of their own this deep, or nothing.
fn step(lines: &[String], deep: usize) -> String {
    let start = format!("\n{}", "    ".repeat(deep));
    let end = if lines.is_empty() { String::new() } else { format!("\n{start}") };
    lines.join(&start) + &end
}

/// Whether an error is one that this file knows by itself, as Rust asks that. Every file knows those of the system.
fn is_known(one: &Binding) -> String {
    let own = one.errors.iter().map(|error| &error.name);
    let library = one.library_errors.iter().map(|(error, _)| &error.name);
    let parse = one.reads_numbers.then(|| "crn::ParseError".to_owned());

    let all = own.chain(library).chain(&parse);
    let all = all.map(|name| format!("error.is::<super::{name}>() || "));
    all.collect::<String>() + "error.is::<std::io::Error>()"
}

/// Writes the exception for an error that is known.
fn exception(out: &mut Rust, one: &Binding) {
    let is_open = one.errors.iter().any(|error| error.is_open_error);
    let history = if one.contexts || is_open { "history" } else { "_" };
    let has_fields = |error: &PyClass| error.fields.iter().any(|field| field.is_public);
    let is_used = !one.errors.is_empty()
        || one.contexts
        || one.library_errors.iter().any(|(error, _)| has_fields(error));
    let py = if is_used { "py" } else { "_" };

    let head = format!(
        "
/// The exception for an error whose text does not stop.
#[allow(dead_code)]
fn __exception({py}: pyo3::Python<'_>, error: &(dyn std::error::Error + 'static), {history}: bool) -> pyo3::PyErr {{"
    );
    out.line(1, &head, None);

    one.errors.iter().filter(|error| error.is_open_error).for_each(|error| below(out, error));

    if !one.contexts {
        kinds(out, one);
        return out.line(1, "}", None);
    }

    out.line(2, "let made = {", None);
    kinds(out, one);
    out.line(2, "};", None);
    out.line(2, "if history {", None);
    earlier(out, one);
    out.line(2, "}", None);
    out.line(2, "made", None);
    out.line(1, "}", None);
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
        let made = format!("pyo3::exceptions::Py{exception}::new_err(error.to_string())");
        own(out, error, &made, start);
        start = "} else ";
    }
    for error in &one.errors {
        let made = format!("crn::thrown(&py.get_type::<{}>(), error.to_string())", error.name);
        own(out, error, &made, start);
        start = "} else ";
    }

    if start.is_empty() {
        return out.line(2, "crn::other(error)", None);
    }
    out.line(2, "} else {", None);
    out.line(3, "crn::other(error)", None);
    out.line(2, "}", None);
}

/// Writes how an error in the place of one above it becomes its own exception, and never that of the one above.
fn below(out: &mut Rust, error: &PyClass) {
    let origin = Some(error.span);
    let name = &error.name;
    out.line(2, &format!("if let Some(own) = error.downcast_ref::<super::{name}>() {{"), origin);
    out.line(3, "if let Some(one) = own.__whole() {", origin);
    let wrong = format!("\"cannot export {{}} as {}: {{}}\", one.__name(), one", error.python);
    let wrong = format!("pyo3::exceptions::PyTypeError::new_err(format!({wrong}))");

    out.line(4, &format!("return one.__raised(py, history).unwrap_or_else(|| {wrong});"), origin);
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
crn::after(py, &made, previous, |item| __raised(py, item, false));";
    out.line(2, text, None);
}

/// For each file that errors are imported from, the lines that let it go on with its own.
fn near(one: &Binding) -> Vec<String> {
    let mut files: BTreeMap<&String, Vec<String>> = BTreeMap::new();
    for error in one.near.iter().filter(|error| error.is_error) {
        files.entry(&error.binding).or_default().push(format!("error.is::<{}>()", error.rust));
    }

    let files = files.iter().map(|(file, errors)| {
        let call = format!("{file}::__found(py, chain, made, history);");
        let errors = errors.join(" || ");
        format!("if {errors} {{\n            {call}\n            if made.len() > before {{ continue; }}\n        }}")
    });
    files.collect()
}

/// How the type for the errors of a function gives the one that it is.
fn several(function: &PyFunction) -> Option<String> {
    let ty = function.raises_as.as_ref()?;
    let arms = function.raises.iter().map(|error| format!("super::{ty}::{error}(error) => error,"));
    let arms = arms.collect::<Vec<_>>().join("\n            ");
    Some(format!(
        "let error: &(dyn std::error::Error + 'static) = match error.downcast_ref::<super::{ty}>() {{
        Some(error) => match error {{
            {arms}
        }},
        None => error,
    }};"
    ))
}

/// Writes how an error becomes its exception, with its fields. `start` ends the kind before it.
fn own(out: &mut Rust, error: &PyClass, made: &str, start: &str) {
    let origin = Some(error.span);
    let name = &error.name;
    let is_used = error.fields.iter().any(|field| field.is_public);

    let own = if is_used { "own" } else { "_" };
    let line = format!("{start}if let Some({own}) = error.downcast_ref::<super::{name}>() {{");
    out.line(2, &line, origin);
    if !is_used {
        return out.line(3, made, origin);
    }

    out.line(3, &format!("let made = {made};"), origin);
    out.line(3, "let value = made.value(py).as_any();", origin);
    holds(out, error, 3, "value");
    out.line(3, "made", origin);
}
