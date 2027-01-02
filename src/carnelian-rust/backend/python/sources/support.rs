//! What every binding needs.

use pyo3::prelude::*;
use pyo3::sync::PyOnceLock;
use pyo3::IntoPyObjectExt;
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, set_hook, take_hook, AssertUnwindSafe};
use std::sync::{Once, OnceLock};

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

    /// Several of them in a list.
    fn all_to_python(all: &[Self], py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>>
    where
        Self: Sized,
    {
        let items = all.iter().map(|one| one.to_python(py, owns.inside()));
        let items = items.collect::<PyResult<Vec<_>>>()?;
        closed(py, "ListCopy", pyo3::types::PyList::new(py, items)?.into_any(), owns)
    }
}

/// What can come from Python.
pub trait FromPython: Sized {
    /// The value in Rust.
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self>;

    /// Several of them in a list.
    fn all_from_python(given: &Bound<'_, PyAny>) -> PyResult<Vec<Self>> {
        if given.is_instance_of::<pyo3::types::PyString>() {
            let message = "a list is needed here, and this is a str";
            return Err(pyo3::exceptions::PyTypeError::new_err(message));
        }
        let items = given.cast::<pyo3::types::PySequence>()?;
        items.try_iter()?.map(|one| Self::from_python(&one?)).collect()
    }
}

macro_rules! plain {
    ($($ty:ty)*) => {$(
        impl FromPython for $ty {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                given.extract::<$ty>()
            }
        }

        impl ToPython for $ty {
            fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
                self.into_py_any(py)
            }
        }
    )*};
}
plain!(i64 f64 bool String i8 i16 i32 u16 u32 u64 usize f32);

// Many of these are bytes.
impl ToPython for u8 {
    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        self.into_py_any(py)
    }

    fn all_to_python(all: &[Self], py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        Ok(pyo3::types::PyBytes::new(py, all).into_any().unbind())
    }
}

impl FromPython for u8 {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        given.extract()
    }

    fn all_from_python(given: &Bound<'_, PyAny>) -> PyResult<Vec<Self>> {
        given.extract()
    }
}

impl<T: ToPython> ToPython for Vec<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        T::all_to_python(self, py, owns)
    }
}

impl<T: FromPython> FromPython for Vec<T> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        T::all_from_python(given)
    }
}

impl<T: FromPython> FromPython for Option<T> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        match given.is_none() {
            true => Ok(None),
            false => T::from_python(given).map(Some),
        }
    }
}

impl<T: ToPython> ToPython for Option<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        match self {
            Some(one) => one.to_python(py, owns),
            None => Ok(py.None()),
        }
    }
}

impl<T: FromPython> FromPython for Box<T> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        T::from_python(given).map(Box::new)
    }
}

impl<T: ToPython> ToPython for Box<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        (**self).to_python(py, owns)
    }
}

/// Gives a list of Python the items that it has after a call.
pub fn list_changed<T: ToPython>(
    list: &Bound<'_, pyo3::types::PyList>,
    now: &Vec<T>,
) -> PyResult<()> {
    let now = now.to_python(list.py(), Owns::All)?;
    list.set_slice(0, list.len(), now.bind(list.py()))
}

/// Puts a class or an error into the module, with the name that Python shows.
pub fn add_type(
    module: &Bound<'_, PyModule>,
    class: Bound<'_, pyo3::types::PyType>,
    name: &str,
) -> PyResult<()> {
    class.setattr("__module__", module.name()?)?;
    class.setattr("__name__", name)?;
    class.setattr("__qualname__", name)?;
    module.add(name, class)
}

/// Puts a variant into its enum: the class for it, or its only value when it holds nothing.
pub fn add_variant(
    of: &Bound<'_, pyo3::types::PyType>,
    class: Bound<'_, pyo3::types::PyType>,
    name: &str,
    only: Option<Py<PyAny>>,
) -> PyResult<()> {
    class.setattr("__module__", of.getattr("__module__")?)?;
    class.setattr("__name__", name)?;
    class.setattr("__qualname__", format!("{}.{name}", of.name()?))?;
    match only {
        Some(value) => of.setattr(name, value),
        None => of.setattr(name, class),
    }
}

thread_local! {
    static IS_RUNNING: Cell<bool> = const { Cell::new(false) };
    static FRAMES: RefCell<String> = const { RefCell::new(String::new()) };
}
static TRACEBACK: OnceLock<fn(&std::panic::PanicHookInfo<'_>) -> String> = OnceLock::new();

/// Registers how to capture Carnelian frames when a call panics.
pub fn set_traceback(capture: fn(&std::panic::PanicHookInfo<'_>) -> String) {
    let _ = TRACEBACK.set(capture);
}

/// Runs a function. When that stops, Python gets a RuntimeError, and nothing else is written.
pub fn run<T>(call: impl FnOnce() -> T) -> PyResult<T> {
    static QUIET: Once = Once::new();
    QUIET.call_once(|| {
        let before = take_hook();

        set_hook(Box::new(move |why| {
            if IS_RUNNING.get() {
                if let Some(capture) = TRACEBACK.get() {
                    FRAMES.with(|slot| *slot.borrow_mut() = capture(why));
                }
            } else {
                before(why);
            }
        }));
    });

    let was_running = IS_RUNNING.replace(true);
    let ran = catch_unwind(AssertUnwindSafe(call));
    IS_RUNNING.set(was_running);

    ran.map_err(|why| {
        let frames = FRAMES.with(|slot| std::mem::take(&mut *slot.borrow_mut()));
        let text = why.downcast_ref::<String>().cloned();
        let text = text.or_else(|| why.downcast_ref::<&str>().map(|one| one.to_string()));
        let mut message = text.unwrap_or_default();
        if !frames.is_empty() {
            message.push('\n');
            message.push_str(&frames);
        }
        pyo3::exceptions::PyRuntimeError::new_err(message)
    })
}

/// Gives an exception one of the fields of its error.
pub fn holds(exception: &Bound<'_, PyAny>, name: &str, value: PyResult<Py<PyAny>>) {
    let set = value.and_then(|value| exception.setattr(name, value));
    set.unwrap_or_else(|why| why.write_unraisable(exception.py(), None));
}

/// The exception for one error. Where lines of the program stop in its text, that is the exception.
pub fn made(make: impl FnOnce() -> PyErr) -> PyErr {
    run(make).unwrap_or_else(|stop| stop)
}

/// The first of these, where each is caused by the one after it.
pub fn caused(py: Python<'_>, all: Vec<PyErr>) -> PyErr {
    let mut cause = None;
    for one in all.into_iter().rev() {
        one.set_cause(py, cause);
        cause = Some(one);
    }
    cause.expect("an error gives at least its own")
}

/// Puts the exceptions of earlier errors behind this one, each as the `__context__` of the one before.
pub fn after<'a>(
    py: Python<'_>,
    made: &PyErr,
    earlier: Vec<&'a (dyn std::error::Error + 'static)>,
    make: impl Fn(&'a (dyn std::error::Error + 'static)) -> PyErr,
) {
    let mut link = made.value(py).clone();
    for item in earlier {
        while let Ok(next) = link.getattr("__context__").and_then(|next| Ok(next.cast_into()?)) {
            link = next;
        }
        let next = make(item);
        if link.setattr("__context__", next.value(py)).is_err() {
            break;
        }
    }
}

/// The exception for an error that Python has no class for.
pub fn other(error: &(dyn std::error::Error + 'static)) -> PyErr {
    carnelian_std::shared::python::exception(error)
}

/// `Name(field=value)`.
pub fn shown<const N: usize>(
    py: Python<'_>,
    name: &str,
    fields: [(&str, Py<PyAny>); N],
) -> PyResult<String> {
    carnelian_std::shared::python::inside(|| {
        let mut parts = Vec::new();
        for (field, value) in fields {
            parts.push(format!("{field}={}", value.bind(py).repr()?));
        }
        Ok(format!("{name}({})", parts.join(", ")))
    })
}
