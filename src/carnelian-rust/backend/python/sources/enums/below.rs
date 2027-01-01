//! The class for a variant that holds something: how Python makes one, and takes it apart in a `case`.

#[pyo3::pymethods]
#[allow(unreachable_patterns)]
impl {CLASS} {
    #[new]
    {SIGNATURE}
    /// A value of this variant.
    fn new({PARAMS}) -> {RESULT} {
        {PREPARE}let value = super::{ENUM}::{VARIANT} { {VALUES} };
        {CHECK}{MAKE}
    }

    /// The parts, in the order in which a `case` names them.
    #[classattr]
    fn __match_args__() -> ({TYPES}) {
        ({NAMES})
    }
{FIELDS}
}
