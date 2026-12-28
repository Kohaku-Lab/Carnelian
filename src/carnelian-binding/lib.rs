//! The extension module `carnelian._rs`. `src/carnelian/_rs.pyi` declares the same names.

use std::io;

use pyo3::prelude::*;

/// Runs the command and gives its exit code.
#[pyfunction]
fn run(args: Vec<String>) -> PyResult<i32> {
    Ok(carnelian::cli::run(&args, &mut io::stdout(), &mut io::stderr())?)
}

/// The names Python sees.
#[pymodule]
fn _rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("VERSION", carnelian::VERSION)?;
    m.add_function(wrap_pyfunction!(run, m)?)
}
