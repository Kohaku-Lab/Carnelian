//! The class for a variant that holds something: how Python makes one, and takes it apart in a `case`.

#[pyo3::pymethods]
#[allow(unreachable_patterns)]
impl {CLASS} {
    #[new]
    {SIGNATURE}
    /// A value of this variant.
    {ALLOW}fn new({PARAMS}) -> {RESULT} {
        {PREPARE}let value = super::{ENUM}::{VARIANT} { {VALUES} };
        {CHECK}{MAKE}
    }

    /// The parts, in the order in which a `case` names them.
    #[classattr]
    fn __match_args__(
        py: pyo3::Python<'_>,
    ) -> pyo3::PyResult<pyo3::Bound<'_, pyo3::types::PyTuple>> {
        pyo3::types::PyTuple::new(py, [{NAMES}])
    }
{FIELDS}
}
