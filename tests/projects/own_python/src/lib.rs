//! The extension module.
include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// Everything that Python uses.
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn own_python(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    player::python::add_to(module)?;
    team::python::add_to(module)?;
    healing::python::add_to(module)
}
