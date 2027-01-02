//! How Python makes an exception by itself: from the fields, with the text that the error has in the program.

use crate::backend::python::functions::{self, given, signature};
use crate::backend::rust::Rust;
use crate::form::rust::PyClass;
use crate::layout::allow_names;

/// The name of the function that fills a new exception, which is the one at this place.
pub fn filler(at: usize) -> String {
    format!("__fill_{at}")
}

/// Writes the function that fills a new exception of Python from what it is given.
pub fn fills(out: &mut Rust, at: usize, error: &PyClass) {
    let origin = Some(error.span);
    let (params, prepare) = functions::fields(&error.fields);

    // The new object stands before the fields, and no keyword names it.
    let signature = signature(&error.fields, Some("self"));
    let signature = signature.replacen("signature = (", "signature = (__self, /, ", 1);

    let allow = allow_names(error.fields.iter().map(|field| field.name.as_str()));
    let head = format!(
        "
#[pyo3::pyfunction]
#[pyo3(name = {:?})]
{signature}
/// Fills an exception that Python makes.
{allow}fn {}(__self: &pyo3::Bound<'_, pyo3::PyAny>, {params}) -> pyo3::PyResult<()> {{",
        error.python,
        filler(at)
    );

    out.line(1, &head, origin);
    prepare.iter().for_each(|line| out.line(2, line, origin));

    let names: Vec<String> = error.fields.iter().map(given).collect();
    out.line(2, &format!("let own = super::{}::new({});", error.name, names.join(", ")), origin);
    out.line(2, "let text = crn::run(|| own.to_string())?;", origin);
    out.line(2, "__self.setattr(\"args\", (text,))?;", origin);
    holds(out, error, 2, "__self");
    out.line(2, "Ok(())", origin);
    out.line(1, "}", origin);
}

/// Writes how an exception gets the fields of the error `own`.
pub fn holds(out: &mut Rust, error: &PyClass, deep: usize, exception: &str) {
    for field in error.fields.iter().filter(|field| field.is_public) {
        let value = format!("own.{}.to_python({exception}.py(), crn::Owns::Nothing)", field.name);
        let line = format!("crn::holds({exception}, {:?}, {value});", field.python());
        out.line(deep, &line, Some(error.span));
    }
}
