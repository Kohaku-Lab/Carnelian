//! Fields with something right in them, and the constructor that fills them.

use crate::backend::python::handed::taken;
use crate::backend::rust::Rust;
use crate::form::rust::{PyClass, PyParam};

/// The object whose field is meant, as whoever keeps a name of the field has it.
pub fn holder(class: &PyClass) -> &'static str {
    if class.is_handed {
        "crn::live(&self.value)?"
    } else {
        "self.value.clone()"
    }
}

/// The name of a field in Rust and in its trail, and how to reach it.
pub fn field_of(field: &PyParam) -> String {
    let name = &field.name;
    let written = field.python();
    format!("{written:?}, |one| &one.{name}, |one| &mut one.{name}")
}

/// Writes how Python reads and sets a field with something right in it.
pub fn property(out: &mut Rust, field: &PyParam, class: &PyClass, allow: &str) {
    let (python, rust) = (field.python(), &field.rust);
    let (me, of) = (holder(class), field_of(field));
    let data = &class.data;
    let text = format!(
        "\
#[getter]
{allow}fn get_{python}(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {{
    let me = {me};
    crn::part::<{rust}, _>(py, || carnelian_std::own::Field::new(me, {of}))
}}

#[setter]
{allow}fn set_{python}(&self, value: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<()> {{
    let me = {me};
    carnelian_std::own::handed::put::<crn::Here, super::{data}, {rust}>(value, me, {of})
}}"
    );
    out.line(2, &text, Some(class.span));
}

/// The lines that make an object whose fields get things from Python, for parameters that are its fields.
pub fn constructor(one: &PyClass, fields: &[PyParam], given: &[String]) -> Vec<String> {
    let mut lines = taken(fields, ("py_", "hands_"), &one.python, true);
    lines.push(format!("let value_ = super::{}::new({});", one.name, given.join(", ")));
    for field in fields.iter().filter(|field| field.way.is_placed()) {
        let (name, of) = (&field.name, field_of(field));
        lines.push(format!(
            "crn::becomes({name}_from, || carnelian_std::own::Field::new(value_.clone(), {of}));"
        ));
    }
    lines.push("Ok(Self::wrap(value_))".to_owned());
    lines
}
