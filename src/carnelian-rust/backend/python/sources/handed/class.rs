//! A class whose objects can stand right inside of others: an object of Python has a pointer or a place.

impl {TYPE} {
    /// A Python instance holding this object.
    fn wrap(value: super::{TYPE}) -> Self {
        Self { value: carnelian_std::own::handed::Held::whole(value.into()) }
    }
}

impl crn::FromPython for super::{TYPE} {
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        crn::pointer(&given.cast::<{TYPE}>()?.get().value).map(super::crn::{REF})
    }
}

impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{TYPE} {
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        crn::FromPython::from_python(&given)
    }
}

impl crn::ToPython for super::{TYPE} {
    fn to_python(
        &self,
        py: pyo3::Python<'_>,
        _: crn::Owns,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        Ok(pyo3::Py::new(py, {TYPE}::wrap(self.clone()))?.into_any())
    }
}

impl carnelian_std::own::handed::Part<crn::Here> for super::{DATA} {
    type Given = carnelian_std::own::handed::Held<super::crn::{STORAGE}Shared<Self>>;

    const IS_VALUE: bool = false;

    fn shown(
        py: pyo3::Python<'_>,
        name: impl carnelian_std::own::handed::Name<Self>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        let value = carnelian_std::own::handed::Held::part(name);
        Ok(pyo3::Py::new(py, {TYPE} { value })?.into_any())
    }

    fn alone(self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        Ok(pyo3::Py::new(py, {TYPE}::wrap(self.into()))?.into_any())
    }

    fn convert(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self::Given> {
        Ok(given.cast::<{TYPE}>()?.get().value.clone())
    }

    fn ask(
        _: pyo3::Python<'_>,
        given: &mut Self::Given,
        hands: &mut carnelian_std::own::handed::Hands,
    ) -> pyo3::PyResult<()> {
        hands.ask(given).map_err(pyo3::exceptions::PyTypeError::new_err)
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

/// A copy of the data for a function in Rust that somebody wrote by hand, wherever the object stands.
impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{DATA} {
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {
        let place = crn::live(&given.cast::<{TYPE}>()?.get().value)?;
        crn::run(|| Clone::clone(&*place.borrow()))
    }
}
