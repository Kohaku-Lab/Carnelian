//! Things that stand right inside of others, for Python.
//!
//! - `calls`: how a function takes them, and what Python gets of a result
//! - `fields`: how a field shows them and gets another one, and the constructor
//! - `values`: the values and keys among them

mod calls;
mod fields;
mod values;

use crate::backend::python::classes::goes_over;
use crate::backend::python::template::{body, filled};
use crate::backend::rust::Rust;
use crate::form::rust::{Binding, PyClass, PyFunction, PyNear};
use crate::types::Type;

pub use calls::{argument, needs_py, placed, placing, receiver, result, run, taken, Facts};
pub use fields::{constructor, property};
pub use values::values;

/// How arguments go over, and what an object stands for.
const BASE: &str = include_str!("../sources/handed/base.rs");
/// Arguments that a function borrows where they stand.
const LENDING: &str = include_str!("../sources/handed/lending.rs");
/// An object that has a pointer or a place.
const CLASS: &str = include_str!("../sources/handed/class.rs");
/// How two of them compare.
const EQUAL: &str = include_str!("../sources/handed/equal.rs");
/// Copies of one.
const COPIES: &str = include_str!("../sources/handed/copies.rs");
/// One of another file.
const NEAR: &str = include_str!("../sources/handed/near.rs");

/// Whether a binding meets anything that stands right inside of something else.
pub fn needed(one: &Binding) -> bool {
    let is_own = |ty: &Type| ty.has(&|ty| matches!(ty, Type::Own(_)));
    let has_params = |one: &PyFunction| one.params.iter().any(|param| param.way.is_placed());
    one.classes.iter().any(|class| class.is_handed || class.fields.iter().any(|f| is_own(&f.ty)))
        || one.near.iter().any(|near| near.is_handed)
        || one.all_functions().any(|one| has_params(one) || is_own(&one.gives))
}

/// Writes what such a binding needs in its `crn`.
pub fn support(out: &mut Rust) {
    out.line(0, "", None);
    out.line(2, body(BASE), None);
    out.line(0, "", None);
    out.line(2, body(LENDING), None);
}

/// Writes how the objects of a class go over that have a pointer or a place.
pub fn class(out: &mut Rust, one: &PyClass) {
    let (handle, storage) = kind(one.owns_parts);
    let given = if one.exact.is_some() { ".map(Into::into)" } else { "" };
    let held = "carnelian_std::own::handed::Held::whole(value.into())";
    let [wrapped, sent] = goes_over(one, held);

    let places = [
        ("TYPE", one.name.as_str()),
        ("DATA", &one.data),
        ("REF", handle),
        ("STORAGE", storage),
        ("GIVEN", given),
        ("WRAPPED", &wrapped),
        ("SENT", &sent),
    ];
    out.line(0, "", None);
    out.line(1, &filled(CLASS, &places), Some(one.span));
}

/// The type of what an object of Python has for such a class.
pub fn holds(one: &PyClass) -> String {
    let (_, storage) = kind(one.owns_parts);
    format!("carnelian_std::own::handed::Held<super::crn::{storage}Shared<super::{}>>", one.data)
}

/// Writes how two objects of such a class compare.
pub fn equal(out: &mut Rust, one: &PyClass) {
    out.line(2, body(EQUAL), Some(one.span));
    out.line(0, "", None);
}

/// Writes how such an object is copied.
pub fn copies(out: &mut Rust, one: &PyClass) {
    out.line(2, body(COPIES), Some(one.span));
}

/// The handle and the kind of pointer of a class.
pub fn kind(owns_parts: bool) -> (&'static str, &'static str) {
    if owns_parts {
        ("OwnRef", "own::")
    } else {
        ("Ref", "")
    }
}

/// Writes how the objects of a class of another file do.
pub fn near(out: &mut Rust, one: &PyNear) {
    let Some(data) = one.data.as_ref().filter(|_| one.is_handed) else { return };
    out.line(0, "", None);
    out.line(1, &filled(NEAR, &[("TYPE", data), ("BINDING", &one.binding)]), None);
}
