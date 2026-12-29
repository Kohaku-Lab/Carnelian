//! Sets, for a binding that has some.

impl<T: ToPython + std::hash::Hash + Eq> ToPython for carnelian_std::Set<T> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        let set = pyo3::types::PySet::empty(py)?;
        for one in self {
            set.add(one.to_python(py, owns.inside())?)?;
        }
        closed(py, "SetCopy", set.into_any(), owns)
    }
}

impl<T: FromPython + std::hash::Hash + Eq> FromPython for carnelian_std::Set<T> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        let set = given.py().import("collections.abc")?.getattr("Set")?;
        if !given.is_instance(&set)? {
            let kind = given.get_type().name()?;
            let message = format!("a set is needed here, and this is a {kind}");
            return Err(pyo3::exceptions::PyTypeError::new_err(message));
        }
        given.try_iter()?.map(|one| T::from_python(&one?)).collect()
    }
}

/// Gives a set of Python what is in it after a call.
pub fn set_changed<T: ToPython + std::hash::Hash + Eq>(
    set: &Bound<'_, pyo3::types::PySet>,
    now: &carnelian_std::Set<T>,
) -> PyResult<()> {
    let now = now.to_python(set.py(), Owns::All)?;
    set.clear();
    set.call_method1("update", (now,)).map(|_| ())
}
