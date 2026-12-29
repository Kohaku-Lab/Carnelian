//! An extension module that has one for each file.

use pyo3::prelude::*;

#[allow(dead_code)]
mod program;
#[allow(dead_code)]
mod traceback {
{TRACEBACK}
}

/// Carnelian line-origin map for `program.rs`.
const MAP: &str = include_str!("program.tb");

/// Captures the Carnelian call stack on a panic.
fn capture(info: &std::panic::PanicHookInfo<'_>) -> String {
    traceback::frames(info, MAP)
}

/// What Python loads.
#[pymodule]
fn {NAME}(all: &Bound<'_, PyModule>) -> PyResult<()> {
    {PARTS}
    Ok(())
}
