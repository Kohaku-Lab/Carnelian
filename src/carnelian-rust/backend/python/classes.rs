//! Classes: the object of Rust in one of Python.

use crate::backend::python::functions::{self, function, given, many, signature};
use crate::backend::python::template::{deeper, filled};
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{Pointers, PyClass, PyConst, PyParam};
use crate::layout::is_lower_type;
use crate::program::by_steps;

/// How an object is carried between Python and Rust on one thread.
const SHARED: &str = include_str!("sources/classes/shared.rs");
/// An independent copy of the outer data for handwritten Rust functions.
const DATA: &str = include_str!("sources/classes/data.rs");

/// Writes a class with its fields and methods, and how its objects go over.
pub fn class(out: &mut Rust, one: &PyClass) {
    let origin = Some(one.span);
    let name = &one.name;

    // The object. `is_part` says that somebody else holds what it is a copy of.
    let allow = if is_lower_type(name) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let frozen = if out.pointers == Pointers::Python { ", frozen" } else { "" };
    let fields = if out.pointers == Pointers::Python {
        format!("value: super::{name},")
    } else if by_steps() {
        format!("value: owner::Local<super::{name}>,")
    } else {
        format!("pub(crate) value: super::{name},\n    pub(crate) is_part: bool,")
    };

    let holder = format!(
        "#[pyo3::pyclass(name = {:?}{frozen})]\n{allow}pub struct {name} {{\n    {fields}\n}}",
        one.python
    );

    out.line(0, "", None);
    doc(out, 1, "///", &one.doc, origin);
    out.line(1, &holder, origin);

    // Its methods in Python.
    out.line(1, &format!("\n#[pyo3::pymethods]\nimpl {name} {{"), origin);
    make(out, one);
    class_attrs(out, &one.consts);
    for field in one.fields.iter().filter(|field| field.is_public) {
        out.line(0, "", None);
        property(out, field, one);
    }
    for method in &one.methods {
        out.line(0, "", None);
        function(out, method, Some(name));
    }

    out.line(0, "", None);
    every_class(out, one);
    out.line(1, "}", origin);

    goes_over(out, one);
}

/// Writes `#[classattr]` getters for public class or enum constants.
pub fn class_attrs(out: &mut Rust, consts: &[PyConst]) {
    for (at, one) in consts.iter().enumerate() {
        out.line(0, "", None);

        let text = format!(
            "\
#[classattr]
#[pyo3(name = {:?})]
fn __crn_const_{at}(py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {{
    {}
}}",
            one.python, one.rust_expr
        );
        out.line(2, &text, Some(one.span));
    }
}

/// Writes how Python makes an object.
fn make(out: &mut Rust, one: &PyClass) {
    let origin = Some(one.span);
    if let Some(maker) = &one.maker {
        return functions::made(out, maker);
    }

    let fields = one.taken();
    let (params, prepare) = functions::fields(&fields);
    let names: Vec<String> = fields.iter().map(given).collect();

    out.line(2, "#[new]", origin);
    out.line(2, &signature(&fields, None), origin);
    let result = if prepare.is_empty() { "Self" } else { "pyo3::PyResult<Self>" };
    out.line(2, &format!("fn new({params}) -> {result} {{"), origin);
    prepare.iter().for_each(|line| out.line(3, line, origin));

    let value = format!("super::{}::new({})", one.name, names.join(", "));
    let made = if by_steps() {
        format!("Self::wrap({value})")
    } else {
        format!("Self {{ value: {value}, is_part: false }}")
    };
    let made = if prepare.is_empty() { made } else { format!("Ok({made})") };
    out.line(3, &made, origin);
    out.line(2, "}", origin);
}

/// Writes how Python reads and sets a field.
fn property(out: &mut Rust, field: &PyParam, class: &PyClass) {
    let (python, name) = (field.python(), &field.name);

    let (ty, value) = if many(std::slice::from_ref(field)) {
        let path = functions::route(&field.ty);
        let convert =
            format!("crn::Route::read(&{path}, value, &mut crn::Objects::default(), false)?");
        ("&pyo3::Bound<'_, pyo3::PyAny>".to_owned(), convert)
    } else if field.is_given() {
        (format!("crn::Given<{}>", field.rust), "value.value".to_owned())
    } else {
        (field.rust.clone(), "value".to_owned())
    };

    let allow = if python.bytes().any(|b| b.is_ascii_uppercase()) {
        "#[allow(non_snake_case)]\n"
    } else {
        ""
    };

    let (read, change) = if by_steps() {
        ("self.handle()?.borrow()", "self.handle()?.borrow_mut()")
    } else {
        ("self.value", "self.changed()?")
    };

    let receiver = if out.pointers == Pointers::Python { "&self" } else { "&mut self" };
    let get = functions::property(field, &format!("{read}.{name}"));
    let text = format!(
        "\
#[getter]
{allow}fn get_{python}(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {{
    {get}
}}

#[setter]
{allow}fn set_{python}({receiver}, value: {ty}) -> pyo3::PyResult<()> {{
    {change}.{name} = {value};
    Ok(())
}}"
    );
    out.line(2, &text, Some(class.span));
}

/// Writes what every class has: `==`, `repr` and `copy.copy`, unless it says that itself.
fn every_class(out: &mut Rust, one: &PyClass) {
    let origin = Some(one.span);
    let says = |name: &str| one.methods.iter().any(|method| method.name == name);

    if one.is_equal && !says("__eq__") {
        let text = if by_steps() {
            "fn __eq__(&self, other: &Self) -> pyo3::PyResult<bool> {\n    Ok(self.handle()? == other.handle()?)\n}\n"
        } else {
            "fn __eq__(&self, other: &Self) -> bool {\n    self.value == other.value\n}\n"
        };
        out.line(2, text, origin);
    }

    if !says("__repr__") {
        let shown = one.fields.iter().filter(|field| field.is_public);
        let shown = shown.map(|field| {
            let name = field.python();
            format!("({name:?}, self.get_{name}(py)?)")
        });
        let shown: Vec<String> = shown.collect();
        let check = if by_steps() { "self.handle()?;\n    " } else { "" };

        let text = format!(
            "\
fn __repr__(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<String> {{
    {check}crn::shown(py, {:?}, [{}])
}}
",
            one.python,
            shown.join(", ")
        );
        out.line(2, &text, origin);
    }

    copies(out, one);
}

/// How an explicit Python copy becomes independent of its source.
fn copies(out: &mut Rust, one: &PyClass) {
    let text = if by_steps() {
        "\
fn __copy__(&self) -> pyo3::PyResult<Self> {
    Ok(Self::wrap(carnelian_std::Apart::apart(self.handle()?)))
}

fn __deepcopy__(&self, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
    self.__copy__()
}"
    } else {
        "\
fn __copy__(&self) -> Self {
    Self { value: Clone::clone(&self.value), is_part: false }
}

fn __deepcopy__(&self, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> Self {
    self.__copy__()
}"
    };
    out.line(2, text, Some(one.span));
}

/// How a class or enum with a handle goes over on its creating thread.
pub fn shared(name: &str, python: &str, make: &str) -> String {
    let get = format!("self.value.get({python:?})");
    let wrap = "value: owner::Local::new(value)";
    filled(SHARED, &[("MAKE", &deeper(make, 2)), ("TYPE", name), ("GET", &get), ("VALUE", wrap)])
}

/// Writes conversions for the shared handle and its data.
fn handles(out: &mut Rust, one: &PyClass) {
    let make = "Ok(pyo3::Py::new(py, {TYPE}::wrap(self.clone()))?.into_any())";
    let text = if out.pointers == Pointers::Python {
        let make = deeper(make, 2);
        let places: &[(&str, &str)] =
            &[("MAKE", &make), ("TYPE", &one.name), ("GET", "Ok(&self.value)"), ("VALUE", "value")];

        filled(SHARED, places)
    } else {
        shared(&one.name, &one.python, make)
    };

    let data = filled(DATA, &[("HANDLE", &one.name), ("DATA", &one.data)]);
    out.line(0, "", None);
    out.line(1, &text, Some(one.span));
    out.line(0, "", None);
    out.line(1, &data, Some(one.span));
}

/// Writes how an object comes from Python and goes there.
fn goes_over(out: &mut Rust, one: &PyClass) {
    if by_steps() {
        return handles(out, one);
    }
    let (name, python) = (&one.name, &one.python);

    let text = format!(
        "\
impl {name} {{
    /// The object, to be changed.
    pub(crate) fn changed(&mut self) -> pyo3::PyResult<&mut super::{name}> {{
        match self.is_part {{
            true => Err(crn::is_a_copy({python:?})),
            false => Ok(&mut self.value),
        }}
    }}
}}

impl<'a, 'py> pyo3::FromPyObject<'a, 'py> for super::{name} {{
    type Error = pyo3::PyErr;

    fn extract(given: pyo3::Borrowed<'a, 'py, pyo3::PyAny>) -> pyo3::PyResult<Self> {{
        let object = given.cast::<{name}>()?.try_borrow().map_err(|_| crn::is_twice())?;
        Ok(Clone::clone(&object.value))
    }}
}}

impl crn::FromPython for super::{name} {{
    fn from_python(given: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {{
        given.extract()
    }}
}}

impl crn::ToPython for super::{name} {{
    fn to_python(
        &self,
        py: pyo3::Python<'_>,
        owns: crn::Owns,
    ) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {{
        let is_part = owns == crn::Owns::Nothing;
        Ok(pyo3::Py::new(py, {name} {{ value: Clone::clone(self), is_part }})?.into_any())
    }}
}}"
    );

    out.line(0, "", None);
    out.line(1, &text, Some(one.span));
}
