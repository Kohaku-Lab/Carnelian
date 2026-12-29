//! Dicts, for a binding that has some.

impl<K: ToPython, V: ToPython> ToPython for carnelian_std::Dict<K, V> {
    fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
        let dict = pyo3::types::PyDict::new(py);
        for (key, value) in self {
            dict.set_item(key.to_python(py, owns)?, value.to_python(py, owns.inside())?)?;
        }
        closed(py, "DictCopy", dict.into_any(), owns)
    }
}

impl<K: FromPython + std::hash::Hash + Eq, V: FromPython> FromPython for carnelian_std::Dict<K, V> {
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        let entries = given.cast::<pyo3::types::PyDict>()?.iter();
        entries.map(|(key, one)| Ok((K::from_python(&key)?, V::from_python(&one)?))).collect()
    }
}

/// Gives a dict of Python the entries that it has after a call.
pub fn dict_changed<K: ToPython, V: ToPython>(
    dict: &Bound<'_, pyo3::types::PyDict>,
    now: &carnelian_std::Dict<K, V>,
) -> PyResult<()> {
    let now = now.to_python(dict.py(), Owns::All)?;
    dict.clear();
    dict.update(now.bind(dict.py()).cast()?)
}
