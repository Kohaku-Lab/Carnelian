//! Functions and methods: arguments come over, and the result goes back.

use crate::backend::python::functions::special::{
    as_asked, entered, is_special, more_params, other_result,
};
use crate::backend::rust::values::value;
use crate::backend::rust::{doc, Rust};
use crate::lower::forms::{Owns, PyFunction, PyParam, Way};
use crate::program::MethodKind;
use crate::program::Passing;
use crate::types::Type;

/// Writes a function, or a method of `class`.
pub fn function(out: &mut Rust, one: &PyFunction, class: Option<&str>) {
    let origin = Some(one.span);
    let deep = if class.is_some() { 2 } else { 1 };

    // Its head.
    doc(out, deep, "///", &one.doc, origin);
    let mut line = |deep: usize, text: &str| out.line(deep, text, origin);
    if let Some(attr) = attr_of(class, one.method_kind) {
        line(deep, attr);
    }
    if one.gives_itself {
        return entered(one).iter().for_each(|text| line(deep, text));
    }

    if let Some(mark) = mark_of(one, class) {
        line(deep, &mark);
    }
    line(deep, &head(one, class.is_some()));

    // What stands before the call and after it.
    let (before, after) = around(one);
    before.iter().for_each(|text| line(deep + 1, text));

    let call = kept(one, call(one, class));
    let call = match one.releases {
        true => format!("{}.detach(|| {call})", free(one, "py")),
        false => call,
    };
    let mut ran = format!("crn::run(|| {call})");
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
    ran = as_asked(&one.name, ran, &py);
    line(deep + 1, &ran);
    line(deep, "}");
}

/// A call whose result Python can keep, also where the function only lends it.
fn kept(one: &PyFunction, call: String) -> String {
    let Some(kept) = &one.kept else {
        return call;
    };
    let kept = value(kept, 0);
    match one.raises.is_empty() {
        true => kept.replacen("one", &call, 1),
        false => format!("{call}.map(|one| {kept})"),
    }
}

/// The PyO3 attribute placed above a function or method.
fn attr_of(class: Option<&str>, kind: MethodKind) -> Option<&'static str> {
    match (class.is_none(), kind) {
        (true, _) => Some("#[pyo3::pyfunction]"),
        (false, MethodKind::Static) => Some("#[staticmethod]"),
        (false, MethodKind::Class) => Some("#[classmethod]"),
        (false, MethodKind::Instance) => None,
    }
}

/// What tells PyO3 the name of a function and its parameters. A special method it knows by its name.
fn mark_of(one: &PyFunction, class: Option<&str>) -> Option<String> {
    let me = match (class, one.method_kind) {
        (None, _) | (Some(_), MethodKind::Static) => None,
        (Some(_), MethodKind::Class) => Some("$cls"),
        (Some(_), MethodKind::Instance) => Some("$self"),
    };
    let mark = signature(&one.params, me);

    match is_special(one) {
        true if one.name == "__call__" => {
            let taken = mark.split(", text_signature").next().unwrap_or_default();
            Some(format!("{taken})]"))
        }
        true => None,
        false => Some(mark.replacen('(', &format!("(name = {:?}, ", one.name), 1)),
    }
}

/// Whether PyO3 can give the result to Python without more.
fn goes_as_it_is(one: &PyFunction) -> bool {
    let is_ours = |ty: &Type| ty.key().is_some() || matches!(ty, Type::Dict(..) | Type::Set(_));
    one.owns == Owns::All && !one.gives.has(&is_ours) && one.name != "__iter__"
}

/// The first line of a function.
fn head(one: &PyFunction, is_method: bool) -> String {
    let receiver = match (is_method, one.method_kind) {
        (false, _) | (true, MethodKind::Static) => None,
        (true, MethodKind::Class) => {
            Some(format!("_{}: &pyo3::Bound<'_, pyo3::types::PyType>", free(one, "cls")))
        }

        (true, MethodKind::Instance) => Some(match (one.changes, one.meets_itself) {
            (_, true) => format!("mut {}: pyo3::PyRefMut<'_, Self>", free(one, "self_")),
            (true, _) => "&mut self".to_owned(),
            _ => "&self".to_owned(),
        }),
    };

    // The interpreter, where an error or an object is made.
    let needs_py = !goes_as_it_is(one) || !one.raises.is_empty() || one.releases;
    let interpreter = needs_py.then(|| format!("{}: pyo3::Python<'_>", free(one, "py")));

    let params = receiver.into_iter().chain(interpreter).chain(one.params.iter().map(taken));
    let more = more_params(&one.name).iter().map(|param| (*param).to_owned());
    let params: Vec<String> = params.chain(more).collect();

    let gives = match (other_result(&one.name), goes_as_it_is(one)) {
        (Some(gives), _) => gives,
        (None, true) => one.gives_rust.as_str(),
        (None, false) => "pyo3::Py<pyo3::PyAny>",
    };
    let word = if is_special(one) { "" } else { "call_" };
    format!("fn {word}{}({}) -> pyo3::PyResult<{gives}> {{", one.name, params.join(", "))
}

/// `#[pyo3(signature = ..., text_signature = ...)]`, with `me` before the parameters that Python sees.
pub fn signature(params: &[PyParam], me: Option<&str>) -> String {
    let taken = params.iter().map(|param| match &param.default {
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

/// The value of a parameter that comes as a value of its own.
pub fn given(param: &PyParam) -> String {
    match param.is_given() {
        true => format!("{}.value", param.name),
        false => param.name.clone(),
    }
}

/// The class that holds the objects of a Rust type. It stands in the binding of the file with that type.
fn holder(rust: &str) -> String {
    let own = rust.strip_prefix("super::").unwrap_or(rust);
    match (own.contains("::"), rust.rsplit_once("::")) {
        (true, Some((file, name))) => format!("{file}::python::{name}"),
        _ => own.to_owned(),
    }
}

/// `name: type`, as the function takes it from Python.
pub fn taken(param: &PyParam) -> String {
    let (name, rust) = (&param.name, &param.rust);
    match param.passing {
        Passing::Args => return format!("{name}: &pyo3::Bound<'_, pyo3::types::PyTuple>"),
        Passing::Options => {
            return format!("{name}: Option<&pyo3::Bound<'_, pyo3::types::PyDict>>")
        }
        _ => {}
    }
    let class = holder(rust);

    match param.way {
        Way::Value | Way::Look | Way::Maybe if param.is_given() => {
            format!("{name}: crn::Given<{rust}>")
        }
        Way::Value | Way::Look | Way::Maybe => format!("{name}: {rust}"),
        Way::Text => format!("{name}: &str"),
        Way::Object => format!("{name}: pyo3::PyRef<'_, {class}>"),
        Way::ChangedObject => format!("mut {name}: pyo3::PyRefMut<'_, {class}>"),
        Way::ChangedList => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyList>"),
        Way::ChangedDict => format!("{name}: &pyo3::Bound<'_, pyo3::types::PyDict>"),
        Way::ChangedSet => format!("{name}: &pyo3::Bound<'_, pyo3::types::PySet>"),
    }
}

/// The lines before the call, which get what can be changed, and those that give it back.
pub fn around(one: &PyFunction) -> (Vec<String>, Vec<String>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let (me, itself) = (free(one, "me"), free(one, "self_"));

    // Nothing that changes is there twice.
    for param in &one.params {
        for other in &param.meets {
            let other = if other == "self" { &itself } else { other };
            let object = match param.passing {
                Passing::Options => format!("{}.map(|d| d.as_any().as_unbound())", param.name),
                _ if param.is_given() => format!("{}.object()", param.name),
                _ => format!("Some({}.as_any().as_unbound())", param.name),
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
        let ty = &param.rust;
        match param.passing {
            Passing::Args => before.push(format!("let {name}: {ty} = crn::FromPython::from_python({name}.as_any())?;")),
            Passing::Options => before.push(format!("let {name}: {ty} = match {name} {{ Some(d) => crn::FromPython::from_python(d.as_any())?, None => carnelian_std::Dict::new() }};")),
            _ => {}
        }

        match param.way {
            Way::Object if one.releases => before.push(format!("let {name} = &{name}.value;")),
            Way::ChangedObject => before.push(format!("let {name} = {name}.changed()?;")),
            Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
                let ty = &param.rust;
                before.push(format!("let mut {now} = crn::changing::<{ty}>({name})?;"));

                let kind = match param.way {
                    Way::ChangedList => "list",
                    Way::ChangedDict => "dict",
                    _ => "set",
                };
                after.push(format!("crn::{kind}_changed({name}, &{now})?;"));
            }
            _ => {}
        }
    }
    (before, after)
}

/// The call of the function in Rust.
pub fn call(one: &PyFunction, class: Option<&str>) -> String {
    let args = one.params.iter().map(|param| match param.way {
        Way::Value => given(param),
        Way::Look => format!("&{}", given(param)),
        Way::Maybe => {
            let method = if param.ty.bare().is_slice() { "as_deref" } else { "as_ref" };
            format!("{}.{method}()", given(param))
        }

        Way::Text | Way::ChangedObject => param.name.clone(),
        Way::Object if one.releases => param.name.clone(),
        Way::Object => format!("&{}.value", param.name),
        Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
            format!("&mut {}", now(one, param))
        }
    });
    let args = args.collect::<Vec<String>>().join(", ");

    let of = match (class, one.method_kind, one.changes) {
        (None, _, _) => "super::".to_owned(),
        (Some(class), MethodKind::Static | MethodKind::Class, _) => format!("super::{class}::"),
        (Some(_), MethodKind::Instance, true) => format!("{}.", free(one, "me")),
        (Some(_), MethodKind::Instance, false) => "self.value.".to_owned(),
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
