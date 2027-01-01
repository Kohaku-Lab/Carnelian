//! How deep the values of an enum stand inside of each other.

impl {ENUM} {
    /// Whether at most `left` values stand inside of each other.
    pub(crate) fn crn_fits(value: &super::{ENUM}, left: usize) -> bool {
        let Some(left) = left.checked_sub(1) else { return false };
        match value {
            {WAYS}
        }
    }

    /// Refuses a value that is too deep for Python.
    pub(crate) fn crn_shallow(value: &super::{ENUM}) -> pyo3::PyResult<()> {
        use carnelian_std::shared::python::{too_deep, DEEPEST};
        Self::crn_fits(value, DEEPEST).then_some(()).ok_or_else(too_deep)
    }
}
