//! A log query engine, for Rust and for Python.

// `matcher` writes every order as a comparison of two.
#![allow(clippy::unnecessary_sort_by)]

include!(concat!(env!("OUT_DIR"), "/carnelian.rs"));

/// The extension module, with everything exported to Python.
#[cfg(feature = "python")]
#[pyo3::pymodule]
fn _rs(module: &pyo3::Bound<'_, pyo3::types::PyModule>) -> pyo3::PyResult<()> {
    matcher::python::add_to(module)
}
