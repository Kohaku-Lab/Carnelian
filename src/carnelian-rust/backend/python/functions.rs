//! Functions and methods: arguments come over, and the result goes back.

use crate::backend::rust::values::value;
use crate::backend::rust::Rust;
use crate::lower::forms::{Owns, PyFunction, PyParam, Way};
use crate::types::Type;

/// Writes a function, or a method of `class`.
pub fn function(out: &mut Rust, one: &PyFunction, class: Option<&str>) {
    let origin = Some(one.span);
    let deep = if class.is_some() { 2 } else { 1 };
    let goes_as_it_is = one.owns == Owns::All && !has_class(&one.gives);

    // The name for the interpreter, which no parameter may have.
    let mut py = "py".to_owned();
    while one.params.iter().any(|param| param.name == py) {
        py.push('_');
    }
    let needs_py = !goes_as_it_is || !one.raises.is_empty();

    // Its head.
    let receiver = class.map(|_| if one.changes { "&mut self" } else { "&self" });
    let interpreter = needs_py.then(|| format!("{py}: pyo3::Python<'_>"));
    let params = one.params.iter().map(taken);
    let params: Vec<String> =
        receiver.map(str::to_owned).into_iter().chain(interpreter).chain(params).collect();
    let gives = match goes_as_it_is {
        true => one.gives_rust.clone(),
        false => "pyo3::Py<pyo3::PyAny>".to_owned(),
    };

    if class.is_none() {
        out.line(deep, "#[pyo3::pyfunction]", origin);
    }
    let mark = signature(&one.params, class.map(|_| "$self"));
    out.line(deep, &mark.replacen('(', &format!("(name = {:?}, ", one.name), 1), origin);
    let head = format!("fn call_{}({})", one.name, params.join(", "));
    out.line(deep, &format!("{head} -> pyo3::PyResult<{gives}> {{"), origin);

    // What stands before the call and after it.
    let (before, after) = around(one);
    before.iter().for_each(|line| out.line(deep + 1, line, origin));

    let mut ran = format!("crn::run(|| {})", call(one, class));
    if !after.is_empty() {
        out.line(deep + 1, &format!("let given_ = {ran};"), origin);
        after.iter().for_each(|line| out.line(deep + 1, line, origin));
        ran = "given_".to_owned();
    }

    // The result.
    if !one.raises.is_empty() {
        ran = format!("{ran}?.map_err(|error| raised({py}, &error))");
    }
    if !goes_as_it_is {
        ran = format!("{ran}?.to_python({py}, crn::Owns::{:?})", one.owns);
    }
    out.line(deep + 1, &ran, origin);
    out.line(deep, "}", origin);
}

/// `#[pyo3(signature = ..., text_signature = ...)]`, with `me` before the parameters that Python sees.
pub fn signature(params: &[PyParam], me: Option<&str>) -> String {
    let taken = params.iter().map(|param| match &param.default {
        Some(default) => format!("{} = {}", param.name, value(&default.value, 0)),
        None => param.name.clone(),
    });
    let shown = params.iter().map(|param| match &param.default {
        Some(default) => format!("{}={}", param.python(), default.written),
        None => param.python().to_owned(),
    });

    let taken: Vec<String> = taken.collect();
    let shown: Vec<String> = me.map(str::to_owned).into_iter().chain(shown).collect();
    let shown = format!("({})", shown.join(", "));
    format!("#[pyo3(signature = ({}), text_signature = {shown:?})]", taken.join(", "))
}

/// `name: type`, as the function takes it from Python.
fn taken(param: &PyParam) -> String {
    let (name, rust) = (&param.name, &param.rust);
    let class = rust.trim_start_matches("super::");

    match param.way {
        Way::Value | Way::Look => format!("{name}: {rust}"),
        Way::Text => format!("{name}: &str"),
        Way::Object => format!("{name}: pyo3::PyRef<'_, {class}>"),
        Way::ChangedObject => format!("mut {name}: pyo3::PyRefMut<'_, {class}>"),
        Way::ChangedList => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyList>"),
        Way::ChangedDict => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyDict>"),
    }
}

/// The lines before the call, which get what can be changed, and those that give it back.
fn around(one: &PyFunction) -> (Vec<String>, Vec<String>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    if one.changes {
        before.push("let me_ = self.changed()?;".to_owned());
    }

    for param in &one.params {
        let (name, python) = (&param.name, param.python());
        match param.way {
            Way::ChangedObject => before.push(format!("let {name} = {name}.changed()?;")),
            Way::ChangedList | Way::ChangedDict => {
                let ty = &param.rust;
                before.push(format!("let mut {python}_now_ = {name}.extract::<{ty}>()?;"));

                let kind = if param.way == Way::ChangedList { "list" } else { "dict" };
                after.push(format!("crn::{kind}_changed({name}, &{python}_now_)?;"));
            }
            _ => {}
        }
    }
    (before, after)
}

/// The call of the function in Rust.
fn call(one: &PyFunction, class: Option<&str>) -> String {
    let args = one.params.iter().map(|param| match param.way {
        Way::Value | Way::Text | Way::ChangedObject => param.name.clone(),
        Way::Look => format!("&{}", param.name),
        Way::Object => format!("&{}.value", param.name),
        Way::ChangedList | Way::ChangedDict => format!("&mut {}_now_", param.python()),
    });
    let args = args.collect::<Vec<String>>().join(", ");

    let of = match (class, one.changes) {
        (None, _) => "super::",
        (Some(_), true) => "me_.",
        (Some(_), false) => "self.value.",
    };
    format!("{of}{}({args})", one.rust)
}

/// Whether a type has a class in it.
fn has_class(ty: &Type) -> bool {
    match ty {
        Type::List(item) => has_class(item),
        Type::Dict(_, value) => has_class(value),
        ty => matches!(ty, Type::Class(_)),
    }
}
