//! Signed integers of arbitrary size in Python and Rust.

use pyo3::types::{PyBytes, PyDict, PyInt};

/// Requests two's-complement bytes in either direction.
fn signed(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let options = PyDict::new(py);
    options.set_item("signed", true)?;
    Ok(options)
}

impl FromPython for carnelian_std::bigint::BigInt {
    /// Reads a Python integer without narrowing it.
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        let py = given.py();
        let int = py.get_type::<PyInt>();
        let bits: usize = int.call_method1("bit_length", (given,))?.extract()?;

        let args = (given, bits / 8 + 1, "little");
        let bytes = int.call_method("to_bytes", args, Some(&signed(py)?))?;
        Ok(Self::from_signed_bytes_le(bytes.cast::<PyBytes>()?.as_bytes()))
    }
}

impl ToPython for carnelian_std::bigint::BigInt {
    /// Returns a Python integer with the same sign and digits.
    fn to_python(&self, py: Python<'_>, _: Owns) -> PyResult<Py<PyAny>> {
        let bytes = PyBytes::new(py, &self.to_signed_bytes_le());
        let int = py.get_type::<PyInt>();
        Ok(int.call_method("from_bytes", (bytes, "little"), Some(&signed(py)?))?.unbind())
    }
}
