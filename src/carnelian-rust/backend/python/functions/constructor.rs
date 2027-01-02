//! A class whose constructor is a user-written method.

use crate::backend::python::conversions;
use crate::backend::python::functions::arguments::{around, call};
use crate::backend::python::functions::calling::free;
use crate::backend::python::functions::identity::many;
use crate::backend::python::functions::params::callable;
use crate::backend::python::handed;
use crate::backend::rust::Rust;
use crate::form::rust::PyFunction;
use crate::layout::allow_names;

/// Writes how Python makes an object where the class has an `__init__`.
pub fn made(out: &mut Rust, one: &PyFunction) {
    let origin = Some(one.span);
    let delayed = many(&one.params);
    let params = (0..one.params.len()).map(|i| conversions::parameter(one, i, delayed));
    let py = free(one, "py");
    let token = (delayed || !one.raises.is_empty() || handed::needs_py(one))
        .then(|| format!("{py}: pyo3::Python<'_>"));
    let params: Vec<String> = token.into_iter().chain(params).collect();

    out.line(2, "#[new]", origin);
    out.line(2, &callable(one, None), origin);
    out.attribute(2, allow_names(one.params.iter().map(|param| param.name.as_str())), origin);
    out.line(2, &format!("fn new({}) -> pyo3::PyResult<Self> {{", params.join(", ")), origin);

    let (mut before, after) = around(one);
    let ran = format!("crn::run(|| {})", call(one, None));
    let ran = handed::run(one, ran, &mut before);
    before.iter().for_each(|text| out.line(3, text, origin));
    let result = free(one, "result");
    out.line(3, &format!("let {result} = {ran};"), origin);
    after.iter().for_each(|text| out.line(3, text, origin));

    let check = if one.raises.is_empty() {
        String::new()
    } else {
        format!(".map_err(|error| __raised({py}, &error, true))?")
    };
    out.line(3, &format!("let value = {result}?{check};"), origin);
    let made = "Ok(Self::wrap(value))";
    out.line(3, made, origin);
    out.line(2, "}", origin);
}
