//! Copies of an object that can stand right inside of others. A copy stands alone.

/// A copy with nothing in common with this one.
fn __copy__(&self) -> pyo3::PyResult<Self> {
    let me = crn::live(&self.value)?;
    let copy = carnelian_std::Apart::apart(&*me.borrow());
    let copy = carnelian_std::own::handed::Whole::begun(copy);
    Ok(Self { value: carnelian_std::own::handed::Held::whole(copy) })
}

/// The same.
fn __deepcopy__(&self, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
    self.__copy__()
}
