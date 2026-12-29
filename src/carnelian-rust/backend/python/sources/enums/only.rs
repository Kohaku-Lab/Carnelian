//! A variant that holds nothing, which is the same object each time.

Self::{VARIANT} => {
    static ONE: pyo3::sync::PyOnceLock<pyo3::Py<pyo3::PyAny>> = pyo3::sync::PyOnceLock::new();
    let one = ONE.get_or_try_init(py, || {
        pyo3::Py::new(py, base.add_subclass({CLASS})).map(pyo3::Py::into_any)
    })?;
    Ok(one.clone_ref(py))
}
