//! Falling-sand cellular automata exposed to Python.

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// The extension module.
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn _rs(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    sand::python::add_to(module)
}
