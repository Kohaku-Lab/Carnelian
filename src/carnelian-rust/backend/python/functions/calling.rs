//! Functions and methods: arguments come over, and the result goes back.

use crate::backend::python::functions::identity;
use crate::backend::python::functions::params::{given, signature, taken};
use crate::backend::python::functions::special::{
    as_asked, entered, is_special, more_params, other_result,
};
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{Owns, PyFunction, PyParam, Way};
use crate::program::{MethodKind, Passing};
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
    let (before, after) = around(one);
    before.iter().for_each(|text| line(deep + 1, text));

    let call = with_handle(one, call(one, class));
    let mut ran = match one.detached {
        Some(numbered) => super::detached::run(one, &call, numbered),
        None if one.releases => format!("crn::run(|| {})", detached(one, call)),
        None => format!("crn::run(|| {call})"),
    };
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

    if identity::tracks(one) && identity::count(&one.gives) > 0 {
        ran = identity::result(one, &ran, &py);
    } else if !goes_as_it_is(one) {
        ran = format!("{ran}?.to_python({py}, crn::Owns::{:?})", one.owns);
    }
    ran = as_asked(&one.name, ran, &py);
    line(deep + 1, &ran);
    line(deep, "}");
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
    let is_ours = |ty: &Type| {
        ty.key().is_some()
            || matches!(ty, Type::BigInt | Type::Dict(..) | Type::Set(_))
            || matches!(ty, Type::List(_))
    };
    one.owns == Owns::All && !one.gives.has(&is_ours) && one.name != "__iter__"
}

/// The first line of a function.
fn head(one: &PyFunction, is_method: bool) -> String {
    let receiver = match (is_method, one.method_kind) {
        (false, _) | (true, MethodKind::Static) => None,
        (true, MethodKind::Class) => {
            Some(format!("_{}: &pyo3::Bound<'_, pyo3::types::PyType>", free(one, "cls")))
        }

        (true, MethodKind::Instance) if one.on_handle => Some("&self".to_owned()),
        (true, MethodKind::Instance) => Some(match (one.changes, one.meets_itself) {
            (_, true) => format!("mut {}: pyo3::PyRefMut<'_, Self>", free(one, "self_")),
            (true, _) => "&mut self".to_owned(),
            _ => "&self".to_owned(),
        }),
    };

    // The interpreter, where an error or an object is made.
    let delayed = identity::many(&one.params);
    let needs_py = !goes_as_it_is(one)
        || !one.raises.is_empty()
        || one.releases
        || delayed && one.params.iter().any(identity::later);
    let interpreter = needs_py.then(|| format!("{}: pyo3::Python<'_>", free(one, "py")));

    let params =
        receiver.into_iter().chain(interpreter).chain(one.params.iter().map(|p| taken(p, delayed)));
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

/// The lines before the call, which get what can be changed, and those that give it back.
pub fn around(one: &PyFunction) -> (Vec<String>, Vec<String>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let (me, itself) = (free(one, "me"), free(one, "self_"));

    if identity::tracks(one) {
        identity::prepare(one, &mut before, &mut after);
    } else {
        identity::check_arguments(&mut before, &one.params, &itself);
    }

    // What can be changed.
    match (one.changes, one.meets_itself) {
        _ if one.on_handle => before.push(format!("let {me} = &self.value;")),
        (_, true) => before.push(format!("let {me} = {itself}.changed()?;")),
        (true, _) => before.push(format!("let {me} = self.changed()?;")),
        _ => {}
    }

    for param in &one.params {
        argument(one, param, &mut before, &mut after);
    }
    (before, after)
}

/// Preparation and writeback for a parameter not read by the identity table.
fn argument(one: &PyFunction, param: &PyParam, before: &mut Vec<String>, after: &mut Vec<String>) {
    if (identity::many(&one.params) || identity::tracks(one) && param.way.is_changed())
        && identity::count(&param.ty) != 0
    {
        return;
    }

    let (name, now) = (&param.name, now(one, param));
    let ty = &param.rust;
    match param.passing {
            Passing::Args => before.push(format!("let {name}: {ty} = crn::FromPython::from_python({name}.as_any())?;")),
            Passing::Options => before.push(format!("let {name}: {ty} = match {name} {{ Some(d) => crn::FromPython::from_python(d.as_any())?, None => carnelian_std::Dict::new() }};")),
            _ => {}
        }

    match param.way {
        Way::Object if one.releases => before.push(format!("let {name} = &{name}.value;")),
        Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
            let shared = !one.releases || one.detached.is_some();
            let change = if shared { "" } else { "mut " };
            before.push(format!("let {change}{now} = crn::changing::<{ty}>({name})?;"));

            let kind = match param.way {
                Way::ChangedList => "list",
                Way::ChangedDict => "dict",
                _ => "set",
            };
            let read = if shared { ".borrow()" } else { "" };
            after.push(format!("crn::{kind}_changed({name}, &{now}{read})?;"));
        }
        _ => {}
    }
}

/// The call of the function in Rust.
pub fn call(one: &PyFunction, class: Option<&str>) -> String {
    let releases = one.releases && one.detached.is_none();

    let args = one.params.iter().map(|param| match param.way {
        Way::Value => given(param),
        Way::Look if param.is_view && !releases => format!("&{}.borrow()", given(param)),
        Way::Look
            if releases
                && !param.is_view
                && matches!(param.ty, Type::List(_) | Type::Dict(..) | Type::Set(_)) =>
        {
            format!("&crn::held({})", given(param))
        }
        Way::Look => format!("&{}", given(param)),

        Way::Maybe => {
            let method = if param.ty.bare().is_slice() { "as_deref" } else { "as_ref" };
            format!("{}.{method}()", given(param))
        }

        Way::Text => param.name.clone(),
        Way::ChangedObject => format!("&mut {}.borrow_mut()", param.name),
        Way::Object if one.releases => param.name.clone(),
        Way::Object => format!("&{}.value", param.name),

        Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
            let temp = now(one, param);
            match (releases, param.is_view) {
                (true, false) => temp,
                (false, true) => format!("&mut {temp}.borrow_mut()"),
                (false, false) => format!("&{temp}"),
                _ => format!("&mut {temp}"),
            }
        }
    });
    let args = args.collect::<Vec<String>>().join(", ");

    let of = match (class, one.method_kind, one.changes) {
        (None, _, _) => "super::".to_owned(),
        (Some(class), MethodKind::Static | MethodKind::Class, _) => format!("super::{class}::"),
        (Some(_), MethodKind::Instance, _) if one.on_handle || one.changes => {
            format!("{}.", free(one, "me"))
        }
        (Some(_), MethodKind::Instance, _) => "self.value.".to_owned(),
    };
    format!("{of}{}({args})", one.rust)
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
pub(super) fn now(one: &PyFunction, param: &PyParam) -> String {
    free(one, &format!("{}_now", param.python()))
}
