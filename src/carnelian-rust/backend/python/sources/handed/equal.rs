//! How two objects compare that can stand right inside of others.

/// Whether both have the same in them.
fn __eq__(&self, other: &Self) -> pyo3::PyResult<bool> {
    let (one, other) = (crn::live(&self.value)?, crn::live(&other.value)?);
    let is_same = one.is_at(&other) || *one.borrow() == *other.borrow();
    Ok(is_same)
}
