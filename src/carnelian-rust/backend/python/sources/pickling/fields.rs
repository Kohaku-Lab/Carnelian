//! How the fields of a class go through `pickle`.

impl {TYPE} {
    /// The names of the fields. An object that was kept with others does not come back.
    const CRN_FIELDS: [&'static str; {COUNT}] = [{NAMES}];

    /// The way out for an object of this class.
    fn crn_leaving(
        py: pyo3::Python<'_>,
    ) -> pyo3::PyResult<{AT}::Leaving<'_>> {
        {AT}::Leaving::of::<Self>(py, "__crn_unpickle")
    }

    /// What stands for an object, which is the same wherever something leads to it.
    pub(crate) fn crn_kept(
        value: &super::{TYPE},
        from: &{AT}::Leaving<'_>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        {FIND}let place = std::ptr::from_ref(&*value.borrow()).addr();
        let from = from.to::<Self>("__crn_unpickle")?;
        from.kept(place, value.clone(), |value: &{HANDLE}, from| {
            Self::crn_parts(&value.borrow(), from)
        })
    }

    /// The object for which one stands.
    pub(crate) fn crn_back(
        given: &pyo3::Bound<'_, pyo3::PyAny>,
    ) -> pyo3::PyResult<super::{TYPE}> {
        {AT}::known::<{HANDLE}>(given){INTO}
    }

    /// The fields, behind a text with their names.
    pub(crate) fn crn_parts(
        me: &super::{DATA},
        from: &{AT}::Leaving<'_>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::types::PyTuple>> {
        {ME}from.all(&Self::CRN_FIELDS.join(", "), [{PARTS}])
    }

    /// An object of the fields with these names. Its `__init__` does not run.
    pub(crate) fn crn_filled(
        what: &str,
        parts: &pyo3::Bound<'_, pyo3::types::PyTuple>,
    ) -> pyo3::PyResult<super::{DATA}> {
        use {AT} as pickled;
        pickled::unchanged({PYTHON:?}, what, &Self::CRN_FIELDS)?;
        {ALL}pickled::sized(parts, {COUNT})?;
        Ok(super::{DATA} { {MADE} })
    }

    /// What `pickle` asks for when it makes something again.
    fn crn_unpickled(
        what: &str,
        parts: &pyo3::Bound<'_, pyo3::types::PyTuple>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        use {AT} as pickled;
        match what {
            pickled::WHOLE => {
                let value = Self::crn_back(&pickled::sized(parts, 1)?.get_item(0)?)?;
                value.to_python(parts.py(), crn::Owns::All)
            }
            pickled::SHARED => pickled::collection(parts),
            _ => {
                let value = {HANDLE}::from(Self::crn_filled(what, parts)?);
                pickled::object(parts.py(), value)
            }
        }
    }
}
