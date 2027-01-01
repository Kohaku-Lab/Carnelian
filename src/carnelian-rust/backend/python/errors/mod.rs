//! Errors: what Rust gives becomes an exception, with what caused it.
//!
//! - `finding`: which exception an error is, in this file or in another one
//! - `making`: how Python makes one by itself

mod finding;
mod making;

use crate::backend::rust::Rust;
use crate::form::rust::Binding;

pub use making::filler;

/// Writes the exceptions, and how an error becomes one.
pub fn errors(out: &mut Rust, one: &Binding) {
    for error in &one.errors {
        let doc = error.doc.as_ref().map_or(String::new(), |text| format!(", {text:?}"));
        let base = error.base.as_ref();
        let base = base.map_or("pyo3::exceptions::PyException", |(path, _)| path);
        // PyO3 declares `new_err<A>` inside the macro. Keep that parameter distinct from the exception.
        let name = if error.name == "A" { "__A" } else { &error.name };
        let made = format!("\npyo3::create_exception!(python, {name}, {base}{doc});");
        out.line(1, &made, Some(error.span));
        if name != error.name {
            out.line(1, &format!("pub use {name} as {};", error.name), Some(error.span));
        }
    }

    let is_raised = one.all_functions().any(|function| !function.raises.is_empty());
    if is_raised || !one.errors.is_empty() || one.known_errors.is_asked {
        finding::raised(out, one);
    }
    one.errors.iter().enumerate().for_each(|(at, error)| making::fills(out, at, error));
}
