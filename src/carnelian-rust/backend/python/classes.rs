//! Classes: the object of Rust in one of Python.

use crate::backend::python::functions::{self, function, given, many, signature};
use crate::backend::python::handed;
use crate::backend::python::pickling::{self, Known};
use crate::backend::python::template::filled;
use crate::backend::rust::{doc, Rust};
use crate::form::rust::{PyClass, PyConst, PyParam};
use crate::layout::is_lower_type;

/// How an object is shared between Python and Rust.
const SHARED: &str = include_str!("sources/classes/shared.rs");
/// An independent copy of the outer data for handwritten Rust functions.
const DATA: &str = include_str!("sources/classes/data.rs");

/// Writes a class with its fields and methods, and how its objects go over.
pub fn class(out: &mut Rust, one: &PyClass, known: &Known) {
    let origin = Some(one.span);
    let name = &one.name;

    // The object.
    let allow = if is_lower_type(name) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let value = match one.is_handed {
        true => handed::holds(one),
        false => format!("super::{}", one.exact.as_ref().unwrap_or(name)),
    };
    let holder = format!(
        "#[pyo3::pyclass(name = {:?}, frozen)]\n{allow}pub struct {name} {{\n    value: {value},\n}}",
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
    pickling::class_methods(out, one);
    out.line(1, "}", origin);

    handles(out, one);
    pickling::class_fields(out, one, known);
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
    let (mut params, mut prepare) = functions::fields(&fields);
    let names: Vec<String> = fields.iter().map(given).collect();

    let is_placed = fields.iter().any(|field| field.way.is_placed());
    if is_placed {
        params = format!("py_: pyo3::Python<'_>, {params}");
        prepare.extend(handed::constructor(one, &fields, &names));
    }

    out.line(2, "#[new]", origin);
    out.line(2, &signature(&fields, None), origin);
    let result = if prepare.is_empty() { "Self" } else { "pyo3::PyResult<Self>" };
    out.line(2, &format!("fn new({params}) -> {result} {{"), origin);
    prepare.iter().for_each(|line| out.line(3, line, origin));

    if is_placed {
        return out.line(2, "}", origin);
    }
    let value = format!("super::{}::new({})", one.name, names.join(", "));
    let made = format!("Self::wrap({value})");
    let made = if prepare.is_empty() { made } else { format!("Ok({made})") };
    out.line(3, &made, origin);
    out.line(2, "}", origin);
}

/// Writes how Python reads and sets a field.
fn property(out: &mut Rust, field: &PyParam, class: &PyClass) {
    let (python, name) = (field.python(), &field.name);

    let allow = if python.bytes().any(|b| b.is_ascii_uppercase()) {
        "#[allow(non_snake_case)]\n"
    } else {
        ""
    };

    if field.way.is_placed() {
        return handed::property(out, field, class, allow);
    }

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

    // What can stand somewhere is found first. Its place is there until the value has gone over.
    let (find, me) = match class.is_handed {
        true => ("let me = crn::live(&self.value)?;\n    ", "me"),
        false => ("", "self.value"),
    };
    let mut get = functions::property(field, &format!("{me}.borrow().{name}"));
    if class.is_handed {
        get = format!("let value = {get};\n    value");
    }

    let text = format!(
        "\
#[getter]
{allow}fn get_{python}(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<pyo3::Py<pyo3::PyAny>> {{
    {find}{get}
}}

#[setter]
{allow}fn set_{python}(&self, value: {ty}) -> pyo3::PyResult<()> {{
    {find}{me}.borrow_mut().{name} = {value};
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
        match one.is_handed {
            true => handed::equal(out, one),
            false => {
                let text =
                    "fn __eq__(&self, other: &Self) -> bool {\n    self.value == other.value\n}\n";
                out.line(2, text, origin);
            }
        }
    }

    if !says("__repr__") {
        let shown = one.fields.iter().filter(|field| field.is_public);
        let shown = shown.map(|field| {
            let name = field.python();
            format!("({name:?}, self.get_{name}(py)?)")
        });
        let shown: Vec<String> = shown.collect();

        let text = format!(
            "\
fn __repr__(&self, py: pyo3::Python<'_>) -> pyo3::PyResult<String> {{
    crn::shown(py, {:?}, [{}])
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
    if one.is_handed {
        return handed::copies(out, one);
    }

    let copy = "carnelian_std::Apart::apart(&self.value)";
    let made = match one.exact {
        Some(_) => format!("Self {{ value: {copy} }}"),
        None => format!("Self::wrap({copy})"),
    };
    let text = format!(
        "\
fn __copy__(&self) -> Self {{
    {made}
}}

fn __deepcopy__(&self, _known: &pyo3::Bound<'_, pyo3::PyAny>) -> Self {{
    self.__copy__()
}}"
    );
    out.line(2, &text, Some(one.span));
}

/// A new object as an object of Python has it, and how any other one goes to Python. One of a class below cannot.
pub fn goes_over(one: &PyClass, held: &str) -> [String; 2] {
    let name = &one.name;
    let Some(exact) = &one.exact else {
        let sent = format!("Ok(pyo3::Py::new(py, {name}::wrap(self.clone()))?.into_any())");
        return ["value".to_owned(), sent];
    };

    let wrapped =
        format!("carnelian_std::own::kin::of::<super::{exact}>(value).expect(\"a new object is of this class\")");
    let sent = format!(
        "\
let Some(value) = carnelian_std::own::kin::of::<super::{exact}>(self) else {{
    let message = format!(\"cannot export {{}} as {}\", carnelian_std::own::kin::name(self));
    return Err(pyo3::exceptions::PyTypeError::new_err(message));
}};
Ok(pyo3::Py::new(py, {name} {{ value: {held} }})?.into_any())",
        one.python
    );
    [wrapped, sent.replace('\n', "\n        ").replace("value: value", "value")]
}

/// Writes conversions for the shared handle and its data.
fn handles(out: &mut Rust, one: &PyClass) {
    if one.is_handed {
        return handed::class(out, one);
    }
    let given = "object.value.clone()";
    let given = if one.exact.is_some() { format!("{given}.into()") } else { given.to_owned() };
    let [wrapped, sent] = goes_over(one, "value");
    let wrapped = if wrapped == "value" { String::new() } else { format!(": {wrapped}") };
    let shared = SHARED.replace("value: {WRAPPED}", &format!("value{wrapped}"));
    let text = filled(&shared, &[("TYPE", &one.name), ("GIVEN", &given), ("SENT", &sent)]);

    let look = match one.owns_parts {
        true => "wrapper.value.borrow()",
        false => "wrapper.value.try_borrow().map_err(|_| crn::is_twice())?",
    };
    let data = filled(DATA, &[("HANDLE", &one.name), ("DATA", &one.data), ("LOOK", look)]);
    out.line(0, "", None);
    out.line(1, &text, Some(one.span));
    out.line(0, "", None);
    out.line(1, &data, Some(one.span));
}
