//! A value in a list, a dict or a field of an object. Python gets a copy of it, or the pointer that it is.

impl carnelian_std::own::handed::Part<crn::Here> for {TYPE} {
    type Given = Option<Self>;

    const IS_VALUE: bool = true;

    fn shown(
        py: pyo3::Python<'_>,
        name: impl carnelian_std::own::handed::Name<Self>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        crn::run(|| name.borrow().to_python(py, crn::Owns::Nothing))?
    }

    fn alone(self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        self.to_python(py, crn::Owns::All)
    }

    fn convert(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self::Given> {
        crn::FromPython::from_python(given).map(Some)
    }

    fn ask(
        _: pyo3::Python<'_>,
        _: &mut Self::Given,
        _: &mut carnelian_std::own::handed::Hands,
    ) -> pyo3::PyResult<()> {
        Ok(())
    }

    fn take(
        given: &mut Self::Given,
        _: &carnelian_std::own::handed::Hands,
        _: &str,
    ) -> Self {
        given.take().expect("a value is taken once")
    }

    fn becomes(_: Self::Given, _: impl carnelian_std::own::handed::Name<Self>) {}
}
