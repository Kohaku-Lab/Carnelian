//! Array arguments of exported functions, with list conversion as the other path.

use crate::backend::python::functions::{argument, free, many, now, passed};
use crate::form::rust::{PyFunction, Way};
use crate::program::BufferAccess::{Copy, Live, Read, Refuse, Write};

/// A number list can be a Python list or a buffer exporter.
pub fn parameter(one: &PyFunction, i: usize, delayed: bool) -> String {
    let p = &one.params[i];
    if one.buffers.as_ref().is_some_and(|plan| plan.inputs.contains_key(&i)) {
        format!("{}: &pyo3::Bound<'_, pyo3::PyAny>", p.name)
    } else {
        argument(p, delayed)
    }
}

/// All exports are pinned and checked before any are read or changed.
pub fn prepare(one: &PyFunction) -> Vec<String> {
    let Some(plan) = &one.buffers else { return Vec::new() };
    let loans = free(one, "arrays");
    let mut lines = Vec::new();
    if plan.inputs.values().any(|(_, how)| !matches!(how, Refuse(_))) {
        lines.push(format!("let mut {loans} = crn::arrays::Inputs::default();"));
    }

    for (&i, (ty, how)) in &plan.inputs {
        let p = &one.params[i];
        let name = &p.name;
        let label = p.python();

        if let Refuse(reason) = how {
            let message = format!("{label}: {reason}");
            lines.push(format!("if !{name}.is_instance_of::<pyo3::types::PyList>() {{ return Err(pyo3::exceptions::PyTypeError::new_err({message:?})); }}"));
        } else {
            let loan = free(one, &format!("array_{i}"));
            let write = matches!(how, Write);
            lines.push(format!(
                "let mut {loan} = {loans}.get::<{ty}>({name}, {label:?}, {write})?;"
            ));
        }
    }

    for &i in plan.inputs.keys() {
        convert(one, i, &mut lines);
    }
    lines
}

/// The list case uses the same conversion and identity table as other containers.
fn convert(one: &PyFunction, i: usize, lines: &mut Vec<String>) {
    let p = &one.params[i];
    let name = &p.name;
    let how = &one.buffers.as_ref().unwrap().inputs[&i].1;
    let loan = free(one, &format!("array_{i}"));
    let delayed = many(&one.params);
    let decl = argument(p, delayed);

    if matches!(how, Refuse(_)) {
        let get = if p.way == Way::ChangedList { "cast" } else { "extract" };
        lines.push(format!("let {decl} = {name}.{get}()?;"));
    } else if matches!(how, Write) {
        let temp = free(one, &format!("list_{i}"));
        lines.push(format!("let {temp};"));
        lines.push(format!("let {decl} = if {loan}.is_some() {{ {temp} = pyo3::types::PyList::empty({name}.py()); &{temp} }} else {{ {name}.cast()? }};"));
    } else {
        let make = if delayed { "crn::Later::Default" } else { "crn::Given::new" };
        let value = if matches!(how, Copy) { "a.read().to_vec()" } else { "Vec::new()" };
        let value = if p.way == Way::Value { value.into() } else { format!("crn::held({value})") };

        let pat = if matches!(how, Copy) { "a" } else { "_" };
        lines.push(format!("let {decl} = match &mut {loan} {{ Some({pat}) => {make}({value}), None => {name}.extract()? }};"));
    }
}

/// The slice call always runs attached. Lists alone keep the ordinary call policy.
pub fn attached(one: &PyFunction, ordinary: String) -> String {
    let Some(plan) = one.buffers.as_ref().filter(|plan| plan.borrows()) else { return ordinary };
    let mut tests = Vec::new();
    let mut before = String::new();

    let args = one
        .params
        .iter()
        .enumerate()
        .map(|(i, p)| {
            let loan = free(one, &format!("array_{i}"));
            let guard = free(one, &format!("guard_{i}"));

            if matches!(plan.inputs.get(&i), Some((_, Live))) {
                tests.push(format!("{loan}.is_some()"));
                let live = "crn::arrays::Live";
                return format!("&match &mut {loan} {{ Some(a) => {live}::Array(a.read()), None => {live}::List(&{}.value) }}", p.name);
            }

            let (method, list, by) = match plan.inputs.get(&i) {
                Some((_, Read)) => ("read", format!("{}.value.borrow()", p.name), "&"),
                Some((_, Write)) => ("write", format!("{}.borrow_mut()", now(one, p)), "&mut "),
                _ => return passed(one, p),
            };
            tests.push(format!("{loan}.is_some()"));
            before.push_str(&format!("let {guard} = {by}{list};\n"));
            format!("match &mut {loan} {{ Some(a) => a.{method}(), None => {by}{guard}[..] }}")
        })
        .collect::<Vec<_>>();

    let call = format!("super::{}({})", plan.entry, args.join(", "));
    format!(
        "if {} {{ crn::run(|| {{ {before} {call} }}) }} else {{ {ordinary} }}",
        tests.join(" || ")
    )
}
