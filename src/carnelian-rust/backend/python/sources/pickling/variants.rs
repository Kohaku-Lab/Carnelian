//! How the variants of an enum go through `pickle`.

impl {ENUM} {
    /// The parts, behind a text that says which variant it is.
    pub(crate) fn crn_parts(
        value: &super::{ENUM},
        from: &{AT}::Leaving<'_>,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::types::PyTuple>> {
        {USES}match value {
            {OUT}
        }
    }
}
