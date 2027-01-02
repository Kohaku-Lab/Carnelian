//! The extension module `carnelian._rs`. `src/carnelian/_rs.pyi` declares the same names.

mod dispatch;

use std::io;
use std::path::PathBuf;

use pyo3::exceptions::PyImportError;
use pyo3::prelude::*;

/// Runs the command and gives its exit code.
#[pyfunction]
fn run(args: Vec<String>) -> PyResult<i32> {
    Ok(carnelian::cli::run(&args, &mut io::stdout(), &mut io::stderr())?)
}

/// Files, each with the name of its module in an extension module.
type Parts = Vec<(String, String)>;

/// Builds a `.crn` file and those around it, which are looked for below `root`, for the Python at this path. Gives the
/// library, its name, and each file with the name of its module in there.
#[pyfunction]
fn extension(
    py: Python<'_>,
    file: PathBuf,
    root: Option<PathBuf>,
    python: String,
) -> PyResult<(String, String, Parts)> {
    let made = py.detach(|| carnelian::cargo::extension(&file, root.as_deref(), &python));
    let made = made.map_err(PyImportError::new_err)?;

    let text = |path: PathBuf| path.to_string_lossy().into_owned();
    let parts = made.parts.into_iter().map(|(path, part)| (text(path), part)).collect();
    Ok((text(made.library), made.name, parts))
}

/// Build one translated function group without importing from the caller's project.
#[pyfunction(signature = (source, python, rejected=None))]
fn specialization(
    py: Python<'_>,
    source: String,
    python: Option<String>,
    rejected: Option<(u64, u128)>,
) -> PyResult<(String, String)> {
    let made = py.detach(|| carnelian::cargo::specialization(&source, python.as_deref(), rejected));
    let made = made.map_err(PyImportError::new_err)?;
    Ok((made.library.to_string_lossy().into_owned(), made.name))
}

/// The names Python sees.
#[pymodule]
fn _rs(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("VERSION", carnelian::VERSION)?;
    m.add_class::<dispatch::Dispatch>()?;
    m.add_function(wrap_pyfunction!(run, m)?)?;
    m.add_function(wrap_pyfunction!(extension, m)?)?;
    m.add_function(wrap_pyfunction!(specialization, m)?)
}
