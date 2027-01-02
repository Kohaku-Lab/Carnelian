//! Functions and methods: arguments come over, and the result goes back.

use crate::backend::python::conversions;
use crate::backend::python::functions::arguments::{around, call};
use crate::backend::python::functions::identity;
use crate::backend::python::functions::params::callable;
use crate::backend::python::functions::special::{
    as_asked, entered, is_special, more_params, other_result,
};
use crate::backend::python::handed;
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{PyFunction, PyParam};
use crate::layout::allow_names;
use crate::program::MethodKind;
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
    if one.name == "__exit__" && one.params.len() == 2 {
        return super::special::exit(one).iter().for_each(|text| line(deep, text));
    }
    if one.gives_itself {
        return entered(one).iter().for_each(|text| line(deep, text));
    }

    if let Some(mark) = mark_of(one, class) {
        line(deep, &mark);
    }
    line(deep, &head(one, class.is_some()));

    // What stands before the call and after it.
    let (mut before, after) = around(one);
    let call = with_handle(one, call(one, class));
    let ran = match one.detached {
        Some(numbered) => super::detached::run(one, &call, numbered),
        None if one.releases => format!("crn::run(|| {})", detached(one, call)),
        None => format!("crn::run(|| {call})"),
    };

    let mut ran = handed::run(one, conversions::attached(one, ran), &mut before);
    before.iter().for_each(|text| line(deep + 1, text));
    if !after.is_empty() {
        let given = free(one, "given");
        line(deep + 1, &format!("let {given} = {ran};"));
        after.iter().for_each(|text| line(deep + 1, text));
        ran = given;
    }

    // The result.
    let py = free(one, "py");
    if !one.raises.is_empty() {
        ran = format!("{ran}?.map_err(|error| __raised({py}, &error, true))");
    }

    ran = over(one, ran, &py);
    ran = as_asked(&one.name, ran, &py);
    line(deep + 1, &ran);
    line(deep, "}");
}

/// What Python gets of the result, where `ran` is the call as a `PyResult`.
fn over(one: &PyFunction, ran: String, py: &str) -> String {
    if let Some(gives) = handed::result(one, &ran, py) {
        gives
    } else if identity::tracks(one) && identity::count(&one.gives) > 0 {
        identity::result(one, &ran, py)
    } else if !goes_as_it_is(one) {
        format!("{ran}?.to_python({py}, crn::Owns::All)")
    } else {
        ran
    }
}

/// A call whose collection handles cannot cross the boundary of the detached closure.
fn detached(one: &PyFunction, mut call: String) -> String {
    if one.returns_handle {
        call = if one.raises.is_empty() {
            format!("crn::contents({call})")
        } else {
            format!("{call}.map(crn::contents)")
        };
    }

    for param in one.params.iter().rev().filter(|p| p.way.is_changed() && !p.is_view) {
        let local = now(one, param);
        call = format!("crn::editing(&mut {local}, |{local}| {call})");
    }
    format!("{}.detach(|| {call})", free(one, "py"))
}

/// A call whose result has a pointer, so that Python can hold it.
fn with_handle(one: &PyFunction, call: String) -> String {
    let Some(handle) = &one.handle else { return call };
    match (matches!(one.gives, Type::Maybe(_)), one.raises.is_empty()) {
        (false, true) => format!("{handle}::from({call})"),
        (true, true) | (false, false) => format!("{call}.map({handle}::from)"),
        (true, false) => format!("{call}.map(|one| one.map({handle}::from))"),
    }
}

/// The PyO3 attribute placed above a function or method.
fn attr_of(class: Option<&str>, kind: MethodKind) -> Option<&'static str> {
    match (class.is_none(), kind) {
        (true, _) => Some("#[pyo3::pyfunction]"),
        (false, MethodKind::Static) => Some("#[staticmethod]"),
        (false, MethodKind::Class) => Some("#[classmethod]"),
        (false, MethodKind::Instance | MethodKind::Property) => None,
    }
}

/// What tells PyO3 the name of a function and its parameters. A special method it knows by its name.
fn mark_of(one: &PyFunction, class: Option<&str>) -> Option<String> {
    let me = match (class, one.method_kind) {
        (None, _) | (Some(_), MethodKind::Static) => None,
        (Some(_), MethodKind::Class) => Some("$cls"),
        (Some(_), MethodKind::Instance) => Some("$self"),
        (Some(_), MethodKind::Property) => return Some(format!("#[getter({:?})]", one.name)),
    };
    let mark = callable(one, me);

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
    let is_ours = |ty: &Type| {
        ty.key().is_some()
            || matches!(ty, Type::BigInt | Type::Dict(..) | Type::Set(_))
            || matches!(ty, Type::List(_))
    };
    !one.gives.has(&is_ours) && one.name != "__iter__"
}

/// The first line of a function.
fn head(one: &PyFunction, is_method: bool) -> String {
    let receiver = match (is_method, one.method_kind) {
        (false, _) | (true, MethodKind::Static) => None,
        (true, MethodKind::Class) => {
            Some(format!("_{}: &pyo3::Bound<'_, pyo3::types::PyType>", free(one, "cls")))
        }

        (true, MethodKind::Instance) if one.on_handle => Some("&self".to_owned()),
        (true, MethodKind::Instance) if one.changes => Some("&mut self".to_owned()),
        (true, MethodKind::Instance | MethodKind::Property) => Some("&self".to_owned()),
    };

    // The interpreter, where an error or an object is made.
    let delayed = identity::many(&one.params);
    let needs_py = !goes_as_it_is(one)
        || !one.raises.is_empty()
        || one.releases
        || handed::needs_py(one)
        || delayed
            && one
                .params
                .iter()
                .enumerate()
                .any(|(i, p)| identity::later(p) && !conversions::borrows(one, i));

    let interpreter = needs_py.then(|| format!("{}: pyo3::Python<'_>", free(one, "py")));

    let params = receiver
        .into_iter()
        .chain(interpreter)
        .chain((0..one.params.len()).map(|i| conversions::parameter(one, i, delayed)));
    let more = more_params(&one.name).iter().map(|param| (*param).to_owned());
    let params: Vec<String> = params.chain(more).collect();

    let gives = match (other_result(&one.name), goes_as_it_is(one)) {
        (Some(gives), _) => gives,
        (None, true) => one.gives_rust.as_str(),
        (None, false) => "pyo3::Py<pyo3::PyAny>",
    };
    let name = if is_special(one) { &one.name } else { &one.wrapper };
    let names = one.params.iter().map(|param| param.name.as_str()).chain([name.as_str()]);
    let allow = allow_names(names);
    format!("{allow}fn {name}({}) -> pyo3::PyResult<{gives}> {{", params.join(", "))
}

/// A name that no parameter has.
pub fn free(one: &PyFunction, name: &str) -> String {
    let mut name = name.to_owned();
    while one.params.iter().any(|param| param.python() == name) {
        name.push('_');
    }
    name
}

/// The name for the value that a list or dict has during the call.
pub fn now(one: &PyFunction, param: &PyParam) -> String {
    free(one, &format!("{}_now", param.python()))
}
