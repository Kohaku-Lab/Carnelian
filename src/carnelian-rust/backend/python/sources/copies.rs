//! What is a copy, and what one call gets twice.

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

/// The classes of lists, dicts and sets that refuse to change.
const COPIES_IN_PYTHON: &str = r#"
def refuse(self, *args, **named):
    kind = type(self).__base__.__name__
    raise TypeError(
        f"this {kind} is a copy of what an object holds, which would not change; "
        f"make one of your own with `{kind}(...)`, and give that to the object"
    )


def closed(base, *names):
    changes = dict.fromkeys(["__setitem__", "__delitem__", "clear", "pop", *names], refuse)
    changes["refuse"] = refuse
    changes["__repr__"] = lambda self: repr(base(self))
    changes["__reduce__"] = lambda self: (base, (base(self),))
    return type(base.__name__.title() + "Copy", (base,), {"__slots__": (), **changes})


LISTS = ["append", "extend", "insert", "remove", "reverse", "sort", "__iadd__", "__imul__"]
ListCopy = closed(list, *LISTS)
DictCopy = closed(dict, "popitem", "setdefault", "update", "__ior__")

UPDATES = ["update", "difference_update", "intersection_update", "symmetric_difference_update"]
IN_PLACE = ["__ior__", "__iand__", "__isub__", "__ixor__"]
SetCopy = closed(set, "add", "discard", "remove", *UPDATES, *IN_PLACE)
"#;

/// The error for changing an object that is a copy.
pub fn is_a_copy(name: &str) -> PyErr {
    let message =
        format!("this {name} is a copy of what another object holds, which would not change");
    let repair = "make one of your own with `copy.copy(...)`, and give that to the object";
    pyo3::exceptions::PyTypeError::new_err(format!("{message}; {repair}"))
}

/// The value of a list, dict or set that a function changes. One that is a copy refuses.
pub fn changing<T: FromPython>(given: &Bound<'_, PyAny>) -> PyResult<T> {
    if let Ok(refuse) = given.getattr("refuse") {
        refuse.call0()?;
    }
    T::from_python(given)
}

/// An argument with the object of Python that it comes from. A default has none.
pub struct Given<T> {
    pub value: T,
    object: Option<Py<PyAny>>,
}

impl<T> Given<T> {
    /// The default of a parameter.
    pub fn new(value: T) -> Self {
        Self { value, object: None }
    }

    /// The object of Python.
    pub fn object(&self) -> Option<&Py<PyAny>> {
        self.object.as_ref()
    }
}

impl<'a, 'py, T: FromPython> FromPyObject<'a, 'py> for Given<T> {
    type Error = PyErr;

    fn extract(given: Borrowed<'a, 'py, PyAny>) -> PyResult<Self> {
        let value = T::from_python(&given)?;
        Ok(Self { value, object: Some(given.to_owned().unbind()) })
    }
}

/// Checks that an argument is not what the same call changes, and does not have it in it. In Rust these
/// would be two, and in Python they are one.
pub fn apart(given: Option<&Py<PyAny>>, changed: *mut pyo3::ffi::PyObject) -> PyResult<()> {
    let is_one = given.is_some_and(|given| Python::attach(|py| holds_it(given.bind(py), changed)));
    match is_one {
        true => Err(is_twice()),
        false => Ok(()),
    }
}

/// The error for two arguments that are one, of which one changes.
pub fn is_twice() -> PyErr {
    let message = "one argument is changed, and another one is the same or has it inside";
    let repair = "give one of them as a copy";
    pyo3::exceptions::PyValueError::new_err(format!("{message}; {repair}"))
}

/// Whether `given` is an object, or a list or dict that has it inside.
fn holds_it(given: &Bound<'_, PyAny>, object: *mut pyo3::ffi::PyObject) -> bool {
    if given.as_ptr() == object {
        return true;
    }

    let items = match given.cast::<pyo3::types::PyDict>() {
        Ok(dict) => dict.values().into_any(),
        Err(_) if given.is_instance_of::<pyo3::types::PyString>() => return false,
        Err(_) => given.clone(),
    };
    let Ok(items) = items.try_iter() else {
        return false;
    };
    items.flatten().any(|one| holds_it(&one, object))
}
