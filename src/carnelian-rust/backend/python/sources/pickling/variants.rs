//! How the variants of an enum go through `pickle`.

impl {ENUM} {
    /// The parts, behind a text that says which variant it is.
    pub(crate) fn crn_parts(
        value: &super::{ENUM},
        from: &{AT}::Leaving<'_>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {
        {USES}match value {
            {OUT}
        }
    }

    /// The variant of this name and these parts.
    fn crn_filled(
        what: &str,
        parts: &pyo3::Bound<'_, pyo3::types::PyTuple>,
    ) -> pyo3::PyResult<super::{ENUM}> {
        use {AT} as pickled;
        Ok(match what {
            {BACK}
            _ => {
                let message = format!("this version of {PYTHON} has no {what}");
                return Err(pyo3::exceptions::PyTypeError::new_err(message));
            }
        })
    }
}
