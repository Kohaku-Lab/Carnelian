//! Methods such as `__add__`, which Python calls by itself and asks for something of its own.

use crate::lower::forms::PyFunction;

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
    let (me, ty, get) = match one.local {
        true => ("me", "pyo3::PyRef<'_, Self>", "handle"),
        false => ("mut me", "pyo3::PyRefMut<'_, Self>", "changed"),
    };
    [
        format!("fn {}({me}: {ty}) -> pyo3::PyResult<{ty}> {{", one.name),
        format!(
            "    let object = me.{get}()?;\n    crn::run(|| object.{}())?;\n    Ok(me)",
            one.rust
        ),
        "}".to_owned(),
    ]
}
