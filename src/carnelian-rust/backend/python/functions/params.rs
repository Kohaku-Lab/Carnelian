//! Parameters, as Python sees them and as they come over.

use crate::backend::python::functions::identity::{later, many};
use crate::backend::rust::values::value;
use crate::form::rust::{PyFunction, PyParam, Way};
use crate::program::Passing;
use crate::types::Type;

/// `#[pyo3(signature = ..., text_signature = ...)]`, with `me` before the parameters that Python sees.
pub fn signature(params: &[PyParam], me: Option<&str>) -> String {
    marked(params, me, |_| false)
}

/// The default of a buffer parameter is already native when the caller omits it.
pub fn callable(one: &PyFunction, me: Option<&str>) -> String {
    marked(&one.params, me, |i| one.buffers.as_ref().is_some_and(|p| p.inputs.contains_key(&i)))
}

/// The Python signature, separating native defaults from explicitly supplied objects.
fn marked(params: &[PyParam], me: Option<&str>, buffer: impl Fn(usize) -> bool) -> String {
    let delayed = many(params);
    let taken = params.iter().enumerate().map(|(i, param)| match &param.default {
        Some(default) if buffer(i) => {
            format!("{} = crn::arrays::Arg::Default({})", param.name, value(&default.value, 0))
        }
        Some(default) if param.way.is_placed() => {
            format!("{} = {}({})", param.name, begun(param), value(&default.value, 0))
        }

        Some(default) if delayed && later(param) => {
            format!("{} = crn::Later::Default({})", param.name, value(&default.value, 0))
        }
        Some(default) if param.is_given() => {
            format!("{} = crn::Given::new({})", param.name, value(&default.value, 0))
        }
        Some(default) => format!("{} = {}", param.name, value(&default.value, 0)),
        None => format!("{}{}", param.passing.prefix(), param.name),
    });

    let shown = params.iter().map(|param| match &param.default {
        Some(default) => format!("{}={}", param.python(), default.written),
        None => format!("{}{}", param.passing.prefix(), param.python()),
    });

    let mut taken: Vec<String> = taken.collect();
    let mut shown: Vec<String> = me.map(str::to_owned).into_iter().chain(shown).collect();
    if let Some(at) = PyParam::star_before(params) {
        taken.insert(at, "*".to_owned());
        shown.insert(at + usize::from(me.is_some()), "*".to_owned());
    }
    let shown = format!("({})", shown.join(", "));
    format!("#[pyo3(signature = ({}), text_signature = {shown:?})]", taken.join(", "))
}

/// What makes an argument of a default for something that can stand right inside of something else.
fn begun(param: &PyParam) -> &'static str {
    // A default object that nobody takes has a pointer already.
    match &param.ty {
        Type::Class(..) if !param.way.takes() => "crn::fresh",
        _ => "crn::Handed::Default",
    }
}

/// The value of a parameter that comes as a value of its own.
pub fn given(param: &PyParam) -> String {
    match param.is_given() {
        true => format!("{}.value", param.name),
        false => param.name.clone(),
    }
}

/// `name: type`, as the function takes it from Python.
pub fn taken(param: &PyParam, delayed: bool) -> String {
    let (name, rust) = (&param.name, &param.rust);
    match param.passing {
        Passing::Args => return format!("{name}: &pyo3::Bound<'_, pyo3::types::PyTuple>"),
        Passing::Options => {
            return format!("{name}: Option<&pyo3::Bound<'_, pyo3::types::PyDict>>")
        }
        _ => {}
    }
    if delayed && later(param) {
        return format!("{name}: crn::Later<{rust}>");
    }

    match param.way {
        Way::Value | Way::Look if param.is_given() => {
            format!("{name}: crn::Given<{rust}>")
        }
        Way::Value | Way::Look | Way::ChangedObject => format!("{name}: {rust}"),
        Way::Placed(_) => format!("{name}: crn::Handed<{rust}>"),
        Way::Text => format!("{name}: &str"),
        Way::ChangedList => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyList>"),
        Way::ChangedDict => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyDict>"),
        Way::ChangedSet => format!("{name}: &pyo3::Bound<'_, pyo3::types::PySet>"),
    }
}
