//! Players and their points, for Rust and for Python.

pub mod storage;

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// The extension module. What is marked `@python` stands beside what is bound by hand.
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn _rs(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    rank::python::add_to(module)?;
    storage::python::add_to(module)
}
