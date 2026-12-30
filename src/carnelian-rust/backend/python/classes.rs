//! Classes: the object of Rust in one of Python.

use crate::backend::python::functions::{self, function, given, many, signature};
use crate::backend::python::template::{deeper, filled};
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{Pointers, PyClass, PyConst, PyParam};
use crate::layout::is_lower_type;

/// How an object is carried between Python and Rust on one thread.
const SHARED: &str = include_str!("sources/classes/shared.rs");
/// An independent copy of the outer data for handwritten Rust functions.
const DATA: &str = include_str!("sources/classes/data.rs");

/// Writes a class with its fields and methods, and how its objects go over.
pub fn class(out: &mut Rust, one: &PyClass) {
    let origin = Some(one.span);
    let name = &one.name;

    // The object.
    let allow = if is_lower_type(name) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let frozen = if out.pointers == Pointers::Python { ", frozen" } else { "" };
    let fields = if out.pointers == Pointers::Python {
        format!("value: super::{name},")
    } else {
        format!("value: owner::Local<super::{name}>,")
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

    handles(out, one);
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
    let made = format!("Self::wrap({value})");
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

    let (read, change) = ("self.handle()?.borrow()", "self.handle()?.borrow_mut()");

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
        let text = "fn __eq__(&self, other: &Self) -> pyo3::PyResult<bool> {\n    Ok(self.handle()? == other.handle()?)\n}\n";
        out.line(2, text, origin);
    }

    if !says("__repr__") {
        let shown = one.fields.iter().filter(|field| field.is_public);
        let shown = shown.map(|field| {
            let name = field.python();
            format!("({name:?}, self.get_{name}(py)?)")
        });
        let shown: Vec<String> = shown.collect();
        let check = "self.handle()?;\n    ";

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
    let text = "\
fn __copy__(&self) -> pyo3::PyResult<Self> {
    Ok(Self::wrap(carnelian_std::Apart::apart(self.handle()?)))
}

fn __deepcopy__(&self, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> pyo3::PyResult<Self> {
    self.__copy__()
}";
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
