//! What Python gets for an error that may be any of its family.

use std::error::Error;

use pyo3::exceptions::{PyException, PyIndexError, PyRuntimeError, PyTypeError, PyValueError};
use pyo3::PyErr;

use crate::{Exception, IndexError, Parsed, RuntimeError, TypeError, ValueError};

/// The error that an open one holds, its family, and what was under way before it.
struct Carried<'a> {
    error: &'a (dyn Error + 'static),
    family: &'static str,
    earlier: Vec<&'a (dyn Error + 'static)>,
}

/// What an error holds, if it is an open one.
fn carried<'a>(error: &'a (dyn Error + 'static)) -> Option<Carried<'a>> {
    macro_rules! held {
        ($($kind:ty),*) => {$(
            if let Some(one) = error.downcast_ref::<$kind>() {
                let earlier = one.contexts().collect();
                return Some(Carried { error: one.error(), family: one.family(), earlier });
            }
        )*};
    }
    held!(Exception, ValueError, TypeError, RuntimeError, IndexError);
    None
}

/// The error that an open one holds. Any other is itself.
pub fn held<'a>(error: &'a (dyn Error + 'static)) -> &'a (dyn Error + 'static) {
    carried(error).map_or(error, |one| one.error)
}

/// The errors that an open one got while something closed.
pub fn earlier<'a>(error: &'a (dyn Error + 'static)) -> Vec<&'a (dyn Error + 'static)> {
    carried(error).map_or_else(Vec::new, |one| one.earlier)
}

/// The exception for an error that no file has a class for: that of its family, with the same text.
pub fn exception(error: &(dyn Error + 'static)) -> PyErr {
    let (error, family) = match carried(error) {
        Some(one) => (one.error, one.family),
        None => (error, "Exception"),
    };
    if let Some(io) = error.downcast_ref::<std::io::Error>() {
        return std::io::Error::new(io.kind(), io.to_string()).into();
    }

    let text = error.to_string();
    match family {
        "ValueError" => PyValueError::new_err(text),
        "TypeError" => PyTypeError::new_err(text),
        "RuntimeError" => PyRuntimeError::new_err(text),
        "IndexError" => PyIndexError::new_err(text),
        _ if error.is::<Parsed>() => PyValueError::new_err(text),
        _ => PyException::new_err(text),
    }
}
