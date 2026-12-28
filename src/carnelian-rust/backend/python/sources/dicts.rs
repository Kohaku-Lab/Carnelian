//! Dicts, for a binding that has some.

impl<K: ToPython, V: ToPython> ToPython for indexmap::IndexMap<K, V> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        let dict = pyo3::types::PyDict::new(py);
        for (key, value) in self {
            dict.set_item(key.to_python(py, owns)?, value.to_python(py, owns.inside())?)?;
        }
        closed(py, "DictCopy", dict.into_any(), owns)
    }
}

/// Gives a dict of Python the entries that it has after a call.
pub fn dict_changed<K: ToPython, V: ToPython>(
    dict: &Bound<'_, pyo3::types::PyDict>,
    now: &indexmap::IndexMap<K, V>,
) -> PyResult<()> {
    let now = now.to_python(dict.py(), Owns::All)?;
    dict.clear();
    dict.update(now.bind(dict.py()).cast()?)
}
