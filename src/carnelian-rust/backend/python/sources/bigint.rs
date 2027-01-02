//! Signed integers of arbitrary size in Python and Rust.

use pyo3::types::{PyBytes, PyDict, PyInt};

/// Requests two's-complement bytes in either direction.
fn signed(py: Python<'_>) -> PyResult<Bound<'_, PyDict>> {
    let options = PyDict::new(py);
    options.set_item("signed", true)?;
    Ok(options)
}

/// A signed word for an exact Python int, or no word when the byte codec is needed.
fn small_integer(given: &Bound<'_, PyAny>) -> PyResult<Option<i64>> {
    // The C API would otherwise accept objects with __index__.
    if !given.is_exact_instance_of::<PyInt>() {
        return Ok(None);
    }
    let mut overflow = 0;
    // SAFETY: given is a live, bound Python int and overflow is writable for the call.
    let word = unsafe { pyo3::ffi::PyLong_AsLongLongAndOverflow(given.as_ptr(), &mut overflow) };

    if overflow != 0 {
        return Ok(None);
    }
    if word == -1 {
        if let Some(error) = PyErr::take(given.py()) {
            return Err(error);
        }
    }
    Ok(Some(word))
}

impl FromPython for carnelian_std::bigint::BigInt {
    /// Reads a Python integer without narrowing it.
    fn from_python(given: &Bound<'_, PyAny>) -> PyResult<Self> {
        if let Some(word) = small_integer(given)? {
            return Ok(Self::from(word));
        }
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
        if let Ok(word) = carnelian_std::bigint::integer(self) {
            return word.into_py_any(py);
        }
        let bytes = PyBytes::new(py, &self.to_signed_bytes_le());
        let int = py.get_type::<PyInt>();
        Ok(int.call_method("from_bytes", (bytes, "little"), Some(&signed(py)?))?.unbind())
    }
}
