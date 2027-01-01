//! Methods such as `__add__`, which Python calls by itself and asks for something of its own.

use crate::backend::python::handed;
use crate::form::rust::{OnPlace, PyFunction};

/// Whether Python calls a method by itself. PyO3 knows it by its name then.
pub fn is_special(one: &PyFunction) -> bool {
    one.name.starts_with("__")
}

/// What Python gives such a method beside its parameters.
pub fn more_params(name: &str) -> &'static [&'static str] {
    match name {
        "__exit__" => &[
            "_kind: &pyo3::Bound<'_, pyo3::PyAny>",
            "_error: &pyo3::Bound<'_, pyo3::PyAny>",
            "_trace: &pyo3::Bound<'_, pyo3::PyAny>",
        ],
        "__pow__" => &["_modulo: &pyo3::Bound<'_, pyo3::PyAny>"],
        _ => &[],
    }
}

/// A Python exception borrowed only for the duration of `__exit__`.
pub fn exit(one: &PyFunction) -> Vec<String> {
    let arguments = more_params("__exit__").join(", ");
    let mut lines = vec![
        format!("fn __exit__(&self, py: pyo3::Python<'_>, {arguments}) -> pyo3::PyResult<()> {{"),
        "    #[derive(Debug)] struct Raised<'a, 'py>(&'a pyo3::Bound<'py, pyo3::PyAny>);".into(),
        "    impl std::error::Error for Raised<'_, '_> {}".into(),
        "    impl std::fmt::Display for Raised<'_, '_> {".into(),
        "        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {".into(),
        "            use pyo3::types::{PyAnyMethods, PyStringMethods};".into(),
        "            match self.0.str() { Ok(s) => f.write_str(&s.to_string_lossy()), Err(_) => f.write_str(\"<exception str() failed>\") }".into(),
        "        }".into(),
        "    }".into(),
    ];

    lines.push("    use pyo3::types::PyAnyMethods;".into());
    lines.push("    let raised_here = Raised(_error);".into());
    lines.push("    let exception = (!_error.is_none()).then_some(&raised_here as &dyn std::error::Error);".into());

    let given = "!_kind.is_none(), exception";
    let call = match &one.on_place {
        Some(how) => {
            lines.push(format!("    {}", handed::receiver(how, "object", "self.value")));
            format!("crn::run(|| {})", placed(one, how, given))
        }
        None => format!("crn::run(|| self.value.{}({given}))", one.rust),
    };

    if one.raises.is_empty() {
        lines[0] = lines[0].replace(", py: pyo3::Python<'_>", "");
        lines.push(format!("    {call}"));
    } else {
        lines.push(format!("    {call}?.map_err(|e| __raised(py, &e, true))"));
    }
    lines.push("}".into());
    lines
}

/// The type of the result that Python asks for, if that is one of its own.
pub fn other_result(name: &str) -> Option<&'static str> {
    match name {
        "__len__" => Some("usize"),
        "__iter__" => Some("pyo3::Py<pyo3::types::PyIterator>"),
        _ => None,
    }
}

/// The result as Python asks for it, where `ran` is the call as a `PyResult`.
pub fn as_asked(name: &str, ran: String, py: &str) -> String {
    match name {
        "__len__" => {
            let wrong = "pyo3::exceptions::PyValueError::new_err(\"__len__() is below 0\")";
            format!("usize::try_from({ran}?).map_err(|_| {wrong})")
        }
        "__iter__" => format!("Ok({ran}?.bind({py}).try_iter()?.unbind())"),
        _ => ran,
    }
}

/// An `__enter__` that gives the object itself, which has to be that of Python.
pub fn entered(one: &PyFunction) -> [String; 3] {
    let (me, ty) = match one.on_handle {
        true => ("me", "pyo3::PyRef<'_, Self>"),
        false => ("mut me", "pyo3::PyRefMut<'_, Self>"),
    };
    let plain = || format!("object.{}()", one.rust);
    let (get, call) = match (&one.on_place, one.on_handle) {
        (Some(how), _) => (handed::receiver(how, "object", "me.value"), placed(one, how, "")),
        (None, true) => ("let object = &me.value;".to_owned(), plain()),
        (None, false) => ("let object = me.changed()?;".to_owned(), plain()),
    };

    [
        format!("fn {}({me}: {ty}) -> pyo3::PyResult<{ty}> {{", one.name),
        format!("    {get}\n    crn::run(|| {call})?;\n    Ok(me)"),
        "}".to_owned(),
    ]
}

/// The call of a method for an `object` that can stand right inside of another one.
fn placed(one: &PyFunction, how: &OnPlace, given: &str) -> String {
    match how {
        OnPlace::Anywhere(data) if given.is_empty() => {
            format!("super::{data}::{}(&*object)", one.rust)
        }
        OnPlace::Anywhere(data) => format!("super::{data}::{}(&*object, {given})", one.rust),
        OnPlace::Handle(_) => format!("object.{}({given})", one.rust),
    }
}
