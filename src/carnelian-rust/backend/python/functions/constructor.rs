//! A class whose constructor is a user-written method.

use crate::backend::python::functions::calling::{around, call, free};
use crate::backend::python::functions::identity::many;
use crate::backend::python::functions::params::{signature, taken};
use crate::backend::rust::Rust;
use crate::form::rust::PyFunction;
use crate::program::by_steps;

/// Writes how Python makes an object where the class has an `__init__`.
pub fn made(out: &mut Rust, one: &PyFunction) {
    let origin = Some(one.span);
    let delayed = many(&one.params);
    let params = one.params.iter().map(|p| taken(p, delayed));
    let py = free(one, "py");
    let token = (delayed || !one.raises.is_empty()).then(|| format!("{py}: pyo3::Python<'_>"));
    let params: Vec<String> = token.into_iter().chain(params).collect();

    out.line(2, "#[new]", origin);
    out.line(2, &signature(&one.params, None), origin);
    out.line(2, &format!("fn new({}) -> pyo3::PyResult<Self> {{", params.join(", ")), origin);

    let (before, after) = around(one);
    before.iter().for_each(|text| out.line(3, text, origin));
    let result = free(one, "result");
    out.line(3, &format!("let {result} = crn::run(|| {});", call(one, None)), origin);
    after.iter().for_each(|text| out.line(3, text, origin));

    let check = if one.raises.is_empty() {
        String::new()
    } else {
        format!(".map_err(|error| raised({py}, &error))?")
    };
    out.line(3, &format!("let value = {result}?{check};"), origin);
    let made =
        if by_steps() { "Ok(Self::wrap(value))" } else { "Ok(Self { value, is_part: false })" };
    out.line(3, made, origin);
    out.line(2, "}", origin);
}
