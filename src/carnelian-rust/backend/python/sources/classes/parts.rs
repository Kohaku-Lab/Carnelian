//! Collections inside dictionary values and tuple parts.

/// The route to a dictionary's values.
pub struct Entries<S>(pub S);

impl<K, V, S> Route<carnelian_std::Dict<K, V>> for Entries<S>
where
    K: FromPython + ToPython + Eq + std::hash::Hash,
    S: Route<V>,
{
    /// The keys and values given by Python.
    fn read(
        &self, given: &Bound<'_, PyAny>, seen: &mut Objects, mutable: bool,
    ) -> PyResult<carnelian_std::Dict<K, V>> {
        let entries = given.cast::<pyo3::types::PyDict>()?.iter();
        entries.map(|(k, v)| Ok((K::from_python(&k)?, self.0.read(&v, seen, mutable)?))).collect()
    }

    /// The dictionary with one Python object per handle.
    fn write(
        &self, value: &carnelian_std::Dict<K, V>, py: Python<'_>, seen: &mut Objects, owns: Owns,
    ) -> PyResult<Py<PyAny>> {
        let dict = pyo3::types::PyDict::new(py);
        for (key, item) in value {
            dict.set_item(key.to_python(py, owns)?, self.0.write(item, py, seen, owns.inside())?)?;
        }
        closed(py, "DictCopy", dict.into_any(), owns)
    }
}

macro_rules! parts {
    ($($count:literal: $($ty:ident $part:ident $at:tt)*;)*) => {$(
        impl<$($ty, $part: Route<$ty>),*> Route<($($ty,)*)> for ($($part,)*) {
            fn read(
                &self, given: &Bound<'_, PyAny>, seen: &mut Objects, mutable: bool,
            ) -> PyResult<($($ty,)*)> {
                let items = given.cast::<pyo3::types::PyTuple>()?;
                if items.len() != $count {
                    let message = format!("a tuple of {} is needed here, and this has {}", $count, items.len());
                    return Err(pyo3::exceptions::PyValueError::new_err(message));
                }
                Ok(($(self.$at.read(&items.get_item($at)?, seen, mutable)?,)*))
            }

            fn write(
                &self, value: &($($ty,)*), py: Python<'_>, seen: &mut Objects, owns: Owns,
            ) -> PyResult<Py<PyAny>> {
                let items = [$(self.$at.write(&value.$at, py, seen, owns.inside())?),*];
                Ok(pyo3::types::PyTuple::new(py, items)?.into_any().unbind())
            }
        }
    )*};
}

parts! {
    1: A X 0;
    2: A X 0 B Y 1;
    3: A X 0 B Y 1 C Z 2;
    4: A X 0 B Y 1 C Z 2 D W 3;
    5: A X 0 B Y 1 C Z 2 D W 3 E V 4;
    6: A X 0 B Y 1 C Z 2 D W 3 E V 4 F U 5;
    7: A X 0 B Y 1 C Z 2 D W 3 E V 4 F U 5 G T 6;
    8: A X 0 B Y 1 C Z 2 D W 3 E V 4 F U 5 G T 6 H S 7;
}
