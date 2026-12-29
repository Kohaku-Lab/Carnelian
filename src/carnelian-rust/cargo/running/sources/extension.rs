//! An extension module that has one for each file.

use pyo3::prelude::*;

#[allow(dead_code)]
mod program;

/// What Python loads.
#[pymodule]
fn {NAME}(all: &Bound<'_, PyModule>) -> PyResult<()> {
    {PARTS}
    Ok(())
}
