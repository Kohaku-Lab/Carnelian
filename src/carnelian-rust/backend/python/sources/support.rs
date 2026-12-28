//! What every binding needs.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::IntoPyObjectExt;
use std::cell::Cell;
use std::panic::{catch_unwind, set_hook, take_hook, AssertUnwindSafe};
use std::sync::Once;

/// How much of a value nobody else has. The rest are copies of what stays in Rust. To change one is
/// refused, because the change would be lost.
#[derive(Clone, Copy, PartialEq)]
pub enum Owns {
    Nothing,
    Outside,
    All,
}

impl Owns {
    /// What holds for the items of a list or a dict.
    pub fn inside(self) -> Owns {
        match self {
            Owns::All => Owns::All,
            _ => Owns::Nothing,
        }
    }
}

/// What can go over to Python.
pub trait ToPython {
    /// The value for Python.
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>>;
}

macro_rules! plain {
    ($($ty:ty)*) => {$(
        impl ToPython for $ty {
            fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
                self.into_py_any(py)
            }
        }
    )*};
}
plain!(i64 f64 bool String);

impl<T: ToPython> ToPython for Vec<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        let items = self.iter().map(|one| one.to_python(py, owns.inside()));
        let items = items.collect::<PyResult<Vec<_>>>()?;
        closed(py, "ListCopy", pyo3::types::PyList::new(py, items)?.into_any(), owns)
    }
}

/// A list or dict that Python may change, or one of the class `name` that refuses it.
pub fn closed(
    py: Python<'_>,
    name: &str,
    value: Bound<'_, PyAny>,
    owns: Owns,
) -> PyResult<Py<PyAny>> {
    static COPIES: PyOnceLock<Py<PyModule>> = PyOnceLock::new();
    if owns != Owns::Nothing {
        return Ok(value.unbind());
    }

    // The text stands as deep in this file as the Rust around it.
    let copies = COPIES.get_or_try_init(py, || {
        let code = py.import("textwrap")?.call_method1("dedent", (COPIES_IN_PYTHON,))?;
        let code = std::ffi::CString::new(code.extract::<String>()?)?;
        PyModule::from_code(py, &code, c"copies.py", c"copies").map(Bound::unbind)
    })?;
    Ok(copies.bind(py).getattr(name)?.call1((value,))?.unbind())
}

/// The classes of lists and dicts that refuse to change.
const COPIES_IN_PYTHON: &str = r#"
def refuse(self, *args, **named):
    kind = type(self).__base__.__name__
    raise TypeError(
        f"this {kind} is a copy of what an object holds, which would not change; "
        f"make one of your own with `{kind}(...)`, and give that to the object"
    )


def closed(base, *names):
    changes = dict.fromkeys(["__setitem__", "__delitem__", "clear", "pop", *names], refuse)
    changes["__reduce__"] = lambda self: (base, (base(self),))
    return type(base.__name__.title() + "Copy", (base,), {"__slots__": (), **changes})


LISTS = ["append", "extend", "insert", "remove", "reverse", "sort", "__iadd__", "__imul__"]
ListCopy = closed(list, *LISTS)
DictCopy = closed(dict, "popitem", "setdefault", "update", "__ior__")
"#;

/// The error for changing an object that is a copy.
pub fn is_a_copy(name: &str) -> PyErr {
    let message =
        format!("this {name} is a copy of what another object holds, which would not change");
    let repair = "make one of your own with `copy.copy(...)`, and give that to the object";
    pyo3::exceptions::PyTypeError::new_err(format!("{message}; {repair}"))
}

/// Gives a list of Python the items that it has after a call.
pub fn list_changed<T: ToPython>(
    list: &Bound<'_, pyo3::types::PyList>,
    now: &Vec<T>,
) -> PyResult<()> {
    let now = now.to_python(list.py(), Owns::All)?;
    list.set_slice(0, list.len(), now.bind(list.py()))
}

/// Puts a class or an error into the module, under whose name Python shows it.
pub fn add_type(
    module: &Bound<'_, PyModule>,
    class: Bound<'_, pyo3::types::PyType>,
) -> PyResult<()> {
    class.setattr("__module__", module.name()?)?;
    module.add(class.name()?, class)
}

thread_local!(static IS_RUNNING: Cell<bool> = const { Cell::new(false) });

/// Runs a function. When that stops, Python gets a RuntimeError, and nothing else is written.
pub fn run<T>(call: impl FnOnce() -> T) -> PyResult<T> {
    static QUIET: Once = Once::new();
    QUIET.call_once(|| {
        let before = take_hook();
        set_hook(Box::new(move |why| {
            if !IS_RUNNING.get() {
                before(why);
            }
        }));
    });

    let was_running = IS_RUNNING.replace(true);
    let ran = catch_unwind(AssertUnwindSafe(call));
    IS_RUNNING.set(was_running);

    ran.map_err(|why| {
        let text = why.downcast_ref::<String>().cloned();
        let text = text.or_else(|| why.downcast_ref::<&str>().map(|one| one.to_string()));
        pyo3::exceptions::PyRuntimeError::new_err(text.unwrap_or_default())
    })
}

/// Gives an exception one of the fields of its error.
pub fn holds(py: Python<'_>, error: &PyErr, name: &str, value: PyResult<Py<PyAny>>) {
    let set = value.and_then(|value| error.value(py).setattr(name, value));
    set.unwrap_or_else(|why| why.write_unraisable(py, None));
}

/// The exception for an error that Python has no class for.
pub fn other(error: &(dyn std::error::Error + 'static)) -> PyErr {
    match error.downcast_ref::<std::io::Error>() {
        Some(error) => std::io::Error::new(error.kind(), error.to_string()).into(),
        None => pyo3::exceptions::PyException::new_err(error.to_string()),
    }
}

/// `Name(field=value)`.
pub fn shown<const N: usize>(
    py: Python<'_>,
    name: &str,
    fields: [(&str, Py<PyAny>); N],
) -> PyResult<String> {
    let mut parts = Vec::new();
    for (field, value) in fields {
        parts.push(format!("{field}={}", value.bind(py).repr()?));
    }
    Ok(format!("{name}({})", parts.join(", ")))
}
