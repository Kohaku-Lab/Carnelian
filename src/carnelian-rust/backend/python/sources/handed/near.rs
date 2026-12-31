//! A class of another file whose objects can stand right inside of others. The binding of that file has all of it.

impl carnelian_std::own::handed::Part<crn::Here> for {TYPE} {
    type Given =
        <Self as carnelian_std::own::handed::Part<{BINDING}::crn::Here>>::Given;

    const IS_VALUE: bool = false;

    fn shown(
        py: pyo3::Python<'_>,
        name: impl carnelian_std::own::handed::Name<Self>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        <Self as carnelian_std::own::handed::Part<{BINDING}::crn::Here>>::shown(py, name)
    }

    fn alone(self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        <Self as carnelian_std::own::handed::Part<{BINDING}::crn::Here>>::alone(self, py)
    }

    fn convert(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self::Given> {
        <Self as carnelian_std::own::handed::Part<{BINDING}::crn::Here>>::convert(given)
    }

    fn ask(
        py: pyo3::Python<'_>,
        given: &mut Self::Given,
        hands: &mut carnelian_std::own::handed::Hands,
    ) -> pyo3::PyResult<()> {
        <Self as carnelian_std::own::handed::Part<{BINDING}::crn::Here>>::ask(py, given, hands)
    }

    fn take(
        given: &mut Self::Given,
        hands: &carnelian_std::own::handed::Hands,
        to: &str,
    ) -> Self {
        hands.take(given, to)
    }

    fn becomes(given: Self::Given, name: impl carnelian_std::own::handed::Name<Self>) {
        given.becomes(name);
    }

    fn is_there(given: &Self::Given, place: &dyn carnelian_std::own::At<Self>) -> bool {
        given.stands_at(place)
    }
}
