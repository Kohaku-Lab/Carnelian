//! Tuples, for a binding that has some.

macro_rules! tuples {
    ($($count:literal: $($part:ident $at:tt)*;)*) => {$(
        impl<$($part: ToPython),*> ToPython for ($($part,)*) {
            fn to_python(&self, py: Python<'_>, owns: Owns) -> PyResult<Py<PyAny>> {
                let parts = [$(self.$at.to_python(py, owns.inside())?),*];
                Ok(pyo3::types::PyTuple::new(py, parts)?.into_any().unbind())
            }
        }

        impl<$($part: FromPython),*> FromPython for ($($part,)*) {
            fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
                let parts = given.cast::<pyo3::types::PyTuple>()?;
                if parts.len() != $count {
                    let message =
                        format!("a tuple of {} is needed here, and this has {}", $count, parts.len());
                    return Err(pyo3::exceptions::PyValueError::new_err(message));
                }
                Ok(($($part::from_python(&parts.get_item($at)?)?,)*))
            }
        }
    )*};
}

tuples! {
    1: A 0;
    2: A 0 B 1;
    3: A 0 B 1 C 2;
    4: A 0 B 1 C 2 D 3;
    5: A 0 B 1 C 2 D 3 E 4;
    6: A 0 B 1 C 2 D 3 E 4 F 5;
    7: A 0 B 1 C 2 D 3 E 4 F 5 G 6;
    8: A 0 B 1 C 2 D 3 E 4 F 5 G 6 H 7;
}
