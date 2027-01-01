//! Array arguments of exported functions, with list conversion as the other path.

use crate::backend::python::functions::{argument, free, many, now, passed};
use crate::form::rust::{PyFunction, PyParam, Way};
use crate::program::BufferAccess::{self, Copy, Live, Read, Refuse, Write};

/// Whether the list case for this parameter is prepared beside its array case.
pub fn borrows(one: &PyFunction, i: usize) -> bool {
    matches!(one.buffers.as_ref().and_then(|p| p.inputs.get(&i)), Some((_, Read | Write | Live)))
}

/// Defaults are native values. Only an explicitly supplied argument can export a buffer.
pub fn parameter(one: &PyFunction, i: usize, delayed: bool) -> String {
    let p = &one.params[i];
    if !one.buffers.as_ref().is_some_and(|plan| plan.inputs.contains_key(&i)) {
        return argument(p, delayed);
    }
    if p.default.is_some() {
        format!("{}: crn::arrays::Arg<'_, {}>", p.name, p.rust)
    } else {
        format!("{}: &pyo3::Bound<'_, pyo3::PyAny>", p.name)
    }
}

/// All exports are pinned and checked before any are read or changed.
pub fn prepare(one: &PyFunction, before: &mut Vec<String>, after: &mut Vec<String>) {
    let Some(plan) = &one.buffers else { return };
    let loans = free(one, "arrays");
    if plan.inputs.values().any(|(_, how)| !matches!(how, Refuse(_))) {
        before.push(format!("let mut {loans} = crn::arrays::Inputs::default();"));
    }

    for (&i, (ty, how)) in &plan.inputs {
        let p = &one.params[i];
        let loan = free(one, &format!("array_{i}"));
        let label = p.python();
        let check = |raw: &str| match how {
            Refuse(why) => {
                format!("crn::arrays::list_only({raw}, {:?})?", format!("{label}: {why}"))
            }
            _ => format!("{loans}.get::<{ty}>({raw}, {label:?}, {})?", matches!(how, Write)),
        };

        let checking = if p.default.is_some() {
            let missing = if matches!(how, Refuse(_)) { "()" } else { "None" };
            format!(
                "match &{} {{ crn::arrays::Arg::Given(raw) => {}, _ => {missing} }}",
                p.name,
                check("raw")
            )
        } else {
            check(&p.name)
        };

        before.push(match how {
            Refuse(_) => format!("{checking};"),
            _ => format!("let mut {loan} = {checking};"),
        });
    }

    for (&i, (_, how)) in &plan.inputs {
        convert(one, i, how, before, after);
    }
}

/// The type-converted argument, or the already evaluated default if it was omitted.
fn supplied(p: &PyParam, default: &str, from: impl FnOnce(&str) -> String) -> String {
    if p.default.is_none() {
        return from(&p.name);
    }
    let given = from("raw");
    format!("match {} {{ crn::arrays::Arg::Default(value) => {default}, crn::arrays::Arg::Given(raw) => {{ let raw = &raw; {given} }} }}", p.name)
}

/// An array that the function keeps has one independent handle per Python object and type.
fn copy(one: &PyFunction, p: &PyParam, loan: &str) -> String {
    let delayed = many(&one.params);
    let make = if delayed { "crn::Later::Default" } else { "crn::Given::new" };
    let default = format!("{make}(value)");

    supplied(p, &default, |raw| {
        let value = match (p.way, delayed) {
            (Way::Value, _) => "a.read().to_vec()".into(),
            (_, false) => "crn::held(a.read().to_vec())".into(),
            (_, true) => {
                let objects = free(one, "objects");
                format!("{objects}.read({raw}, false, false, |_| Ok(a.read().to_vec()))?")
            }
        };
        format!("match &mut {loan} {{ Some(a) => {make}({value}), None => {raw}.extract()? }}")
    })
}

/// Only real Python lists have a handle and participate in writeback.
fn convert(
    one: &PyFunction,
    i: usize,
    how: &BufferAccess,
    before: &mut Vec<String>,
    after: &mut Vec<String>,
) {
    let p = &one.params[i];
    let loan = free(one, &format!("array_{i}"));
    let delayed = many(&one.params);
    let decl = argument(p, delayed);
    if matches!(how, Copy) {
        before.push(format!("let {decl} = {};", copy(one, p, &loan)));
        return;
    }

    if matches!(how, Refuse(_)) {
        let make = if delayed { "crn::Later::Default" } else { "crn::Given::new" };
        let get = if p.way.is_changed() { "cast" } else { "extract" };
        let read = supplied(p, &format!("{make}(value)"), |raw| format!("{raw}.{get}()?"));
        before.push(format!("let {decl} = {read};"));
        return;
    }

    let list = free(one, &format!("list_{i}"));
    let read = supplied(p, "value", |raw| list_value(one, p, raw, delayed));
    let ty = &p.rust;
    before.push(format!(
        "let {list}: Option<{ty}> = if {loan}.is_some() {{ None }} else {{ Some({read}) }};"
    ));
    if matches!(how, Write) {
        let name = &p.name;
        after.push(format!("if let Some(changed) = &{list} {{ crn::list_changed({name}.cast()?, &changed.borrow())?; }}"));
    }
}

/// Reuse the ordinary list checks and the call's identity table for mixed inputs.
fn list_value(one: &PyFunction, p: &PyParam, raw: &str, delayed: bool) -> String {
    let write = p.way.is_changed();
    let object =
        if write { format!("{raw}.cast::<pyo3::types::PyList>()?") } else { raw.to_owned() };
    if delayed {
        let path = format!("crn::Link(crn::Leaf, {})", p.is_view);
        let objects = free(one, "objects");
        format!("crn::Route::read(&{path}, {object}.as_any(), &mut {objects}, {write})?")
    } else if write {
        format!("crn::changing({object})?")
    } else {
        format!("crn::FromPython::from_python({object})?")
    }
}

/// The slice call always runs attached. Lists alone keep the ordinary call policy.
pub fn attached(one: &PyFunction, ordinary: String) -> String {
    let Some(plan) = one.buffers.as_ref().filter(|plan| plan.borrows()) else { return ordinary };
    let mut tests = Vec::new();
    let mut guards = Vec::new();
    let mut lists = Vec::new();
    let mut args = Vec::new();
    for (i, p) in one.params.iter().enumerate() {
        if !borrows(one, i) {
            args.push(passed(one, p));
            continue;
        }

        let loan = free(one, &format!("array_{i}"));
        let list = free(one, &format!("list_{i}"));
        let guard = free(one, &format!("guard_{i}"));
        tests.push(format!("{loan}.is_some()"));
        if p.way.is_changed() {
            lists.push(format!("let {} = {list}.as_ref().unwrap();", now(one, p)));
        } else {
            lists.push(format!("let {} = crn::Given::new({list}.unwrap());", p.name));
        }

        if matches!(plan.inputs[&i].1, Live) {
            let live = "crn::arrays::Live";
            args.push(format!("&match &mut {loan} {{ Some(a) => {live}::Array(a.read()), None => {live}::List({list}.as_ref().unwrap()) }}"));
            continue;
        }

        let (change, borrow, get, method) = if p.way.is_changed() {
            ("mut ", "borrow_mut", "as_deref_mut", "write")
        } else {
            ("", "borrow", "as_deref", "read")
        };
        guards.push(format!("let {change}{guard} = {list}.as_ref().map(|v| v.{borrow}());"));
        args.push(format!(
            "match &mut {loan} {{ Some(a) => a.{method}(), None => {guard}.{get}().unwrap() }}"
        ));
    }

    let call = format!("super::{}({})", plan.entry, args.join(", "));
    let test = tests.join(" || ");
    let guards = guards.join("\n        ");
    let lists = lists.join("\n    ");
    format!("if {test} {{\n    crn::run(|| {{\n        {guards}\n        {call}\n    }})\n}} else {{\n    {lists}\n    {ordinary}\n}}")
}
