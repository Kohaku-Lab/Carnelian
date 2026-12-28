//! Functions and methods: arguments come over, and the result goes back.

use crate::backend::rust::values::value;
use crate::backend::rust::{doc, Rust};
use crate::lower::forms::{Owns, PyFunction, PyParam, Way};
use crate::types::Type;

/// Writes a function, or a method of `class`.
pub fn function(out: &mut Rust, one: &PyFunction, class: Option<&str>) {
    let origin = Some(one.span);
    let deep = if class.is_some() { 2 } else { 1 };

    // Its head.
    doc(out, deep, "///", &one.doc, origin);
    let mut line = |deep: usize, text: &str| out.line(deep, text, origin);
    if class.is_none() {
        line(deep, "#[pyo3::pyfunction]");
    }
    let mark = signature(&one.params, class.map(|_| "$self"));
    line(deep, &mark.replacen('(', &format!("(name = {:?}, ", one.name), 1));
    line(deep, &head(one, class.is_some()));

    // What stands before the call and after it.
    let (before, after) = around(one);
    before.iter().for_each(|text| line(deep + 1, text));

    let mut ran = format!("crn::run(|| {})", call(one, class));
    if !after.is_empty() {
        let given = free(one, "given");
        line(deep + 1, &format!("let {given} = {ran};"));
        after.iter().for_each(|text| line(deep + 1, text));
        ran = given;
    }

    // The result.
    let py = free(one, "py");
    if !one.raises.is_empty() {
        ran = format!("{ran}?.map_err(|error| raised({py}, &error))");
    }
    if !goes_as_it_is(one) {
        ran = format!("{ran}?.to_python({py}, crn::Owns::{:?})", one.owns);
    }
    line(deep + 1, &ran);
    line(deep, "}");
}

/// Whether PyO3 can give the result to Python without more.
fn goes_as_it_is(one: &PyFunction) -> bool {
    one.owns == Owns::All && !has_class(&one.gives)
}

/// The first line of a function.
fn head(one: &PyFunction, is_method: bool) -> String {
    let receiver = is_method.then(|| match (one.changes, one.meets_itself) {
        (_, true) => format!("mut {}: pyo3::PyRefMut<'_, Self>", free(one, "self_")),
        (true, _) => "&mut self".to_owned(),
        _ => "&self".to_owned(),
    });

    // The interpreter, where an error or an object is made.
    let needs_py = !goes_as_it_is(one) || !one.raises.is_empty();
    let interpreter = needs_py.then(|| format!("{}: pyo3::Python<'_>", free(one, "py")));

    let params = receiver.into_iter().chain(interpreter).chain(one.params.iter().map(taken));
    let params: Vec<String> = params.collect();
    let gives = match goes_as_it_is(one) {
        true => one.gives_rust.as_str(),
        false => "pyo3::Py<pyo3::PyAny>",
    };
    format!("fn call_{}({}) -> pyo3::PyResult<{gives}> {{", one.name, params.join(", "))
}

/// `#[pyo3(signature = ..., text_signature = ...)]`, with `me` before the parameters that Python sees.
pub fn signature(params: &[PyParam], me: Option<&str>) -> String {
    let taken = params.iter().map(|param| match &param.default {
        Some(default) if param.is_kept() => {
            format!("{} = crn::Given::new({})", param.name, value(&default.value, 0))
        }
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
        Way::Value | Way::Look | Way::Maybe if param.is_kept() => {
            format!("{name}: crn::Given<{rust}>")
        }
        Way::Value | Way::Look | Way::Maybe => format!("{name}: {rust}"),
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
    let (me, itself) = (free(one, "me"), free(one, "self_"));

    // Nothing that changes is there twice.
    for param in &one.params {
        for other in &param.meets {
            let other = if other == "self" { &itself } else { other };
            let object = match param.is_kept() {
                true => format!("{}.object()", param.name),
                false => format!("Some({}.as_any().as_unbound())", param.name),
            };
            before.push(format!("crn::apart({object}, {other}.as_ptr())?;"));
        }
    }

    // What can be changed.
    match (one.changes, one.meets_itself) {
        (_, true) => before.push(format!("let {me} = {itself}.changed()?;")),
        (true, _) => before.push(format!("let {me} = self.changed()?;")),
        _ => {}
    }

    for param in &one.params {
        let (name, now) = (&param.name, now(one, param));
        match param.way {
            Way::ChangedObject => before.push(format!("let {name} = {name}.changed()?;")),
            Way::ChangedList | Way::ChangedDict => {
                let ty = &param.rust;
                before.push(format!("let mut {now} = crn::changing::<{ty}>({name})?;"));

                let kind = if param.way == Way::ChangedList { "list" } else { "dict" };
                after.push(format!("crn::{kind}_changed({name}, &{now})?;"));
            }
            _ => {}
        }
    }
    (before, after)
}

/// The call of the function in Rust.
fn call(one: &PyFunction, class: Option<&str>) -> String {
    let args = one.params.iter().map(|param| match param.way {
        Way::Value if param.is_kept() => format!("{}.value", param.name),
        Way::Look if param.is_kept() => format!("&{}.value", param.name),

        Way::Maybe => {
            let value = if param.is_kept() { ".value" } else { "" };
            let method = match param.ty.bare() {
                Type::Str | Type::List(_) => "as_deref",
                _ => "as_ref",
            };
            format!("{}{value}.{method}()", param.name)
        }

        Way::Value | Way::Text | Way::ChangedObject => param.name.clone(),
        Way::Look => format!("&{}", param.name),
        Way::Object => format!("&{}.value", param.name),
        Way::ChangedList | Way::ChangedDict => format!("&mut {}", now(one, param)),
    });
    let args = args.collect::<Vec<String>>().join(", ");

    let of = match (class, one.changes) {
        (None, _) => "super::".to_owned(),
        (Some(_), true) => format!("{}.", free(one, "me")),
        (Some(_), false) => "self.value.".to_owned(),
    };
    format!("{of}{}({args})", one.rust)
}

/// A name that no parameter has.
fn free(one: &PyFunction, name: &str) -> String {
    let mut name = name.to_owned();
    while one.params.iter().any(|param| param.python() == name) {
        name.push('_');
    }
    name
}

/// The name for the value that a list or dict has during the call.
fn now(one: &PyFunction, param: &PyParam) -> String {
    free(one, &format!("{}_now", param.python()))
}

/// Whether a type has a class in it.
fn has_class(ty: &Type) -> bool {
    match ty {
        Type::List(item) | Type::Maybe(item) => has_class(item),
        Type::Dict(_, value) => has_class(value),
        ty => matches!(ty, Type::Class(_)),
    }
}
