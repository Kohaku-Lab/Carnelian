//! Conversion of closed unions selected by the Python type, not by trial extraction.

use std::collections::BTreeSet;

use crate::backend::python::template::filled;
use crate::backend::rust::Rust;
use crate::form::rust::Binding;
use crate::layout;
use crate::stdlib::python_value;
use crate::types::{Named, Type};

/// Emits one conversion per distinct union that Python sees, and returns the types of all payloads.
pub(super) fn support(out: &mut Rust, binding: &Binding) -> Vec<Type> {
    let (mut written, mut parts) = (BTreeSet::new(), Vec::new());
    for ty in binding.seen() {
        ty.mapped(&mut |ty| {
            if let Some(one) = ty.union().filter(|one| written.insert(one.name.clone())) {
                write(out, one);
            }
            ty
        });
    }

    // `pickle` takes a hidden one apart by itself, and needs what is in it.
    for ty in binding.types() {
        ty.mapped(&mut |ty| {
            parts.extend(ty.union().into_iter().flat_map(|one| one.members.clone()));
            ty
        });
    }
    parts
}

/// Inputs are selected before extracting them, so conversion errors stay visible.
fn write(out: &mut Rust, one: &Named) {
    let mut read = Vec::new();
    let mut write = Vec::new();
    for ty in &one.members {
        let tag = layout::variant_name(&ty.tag());
        let test = accepts(ty);
        read.push(format!(
            "        if {test} {{ return FromPython::from_python(given).map(Self::{tag}); }}"
        ));
        write.push(format!("            Self::{tag}(value) => value.to_python(py, owns),"));
    }

    let union = format!("super::{}", layout::type_name(&one.name));
    let names: Vec<_> = one.members.iter().map(Type::to_string).collect();
    let source = include_str!("../sources/standard/union.rs");
    let places: &[(&str, &str)] = &[
        ("UNION", &format!("super::{union}")),
        ("TYPES", &names.join(" or ")),
        ("READ", &read.join("\n")),
        ("WRITE", &write.join("\n")),
    ];
    out.line(0, "", None);
    out.line(2, &filled(source, places), None);
}

/// A native Python object or one of the wrappers shown by the defining file.
fn accepts(ty: &Type) -> String {
    let class = match ty.widened() {
        Type::Int | Type::BigInt => "PyInt",
        Type::Bool => "PyBool",
        Type::Float => "PyFloat",
        Type::Str => "PyString",
        Type::Bytes => "PyBytes",
        Type::Distinct(_, inner) => return accepts(inner),
        Type::Class(name, _) => return wrapper(name, layout::handle_name(name)),
        Type::Enum(one) => return wrapper(&one.name, layout::type_name(&one.name)),
        _ => return "false".to_owned(),
    };
    format!("given.is_exact_instance_of::<pyo3::types::{class}>()")
}

/// A standard class, a local class, or a Python class defined in a sibling module.
fn wrapper(path: &str, rust: String) -> String {
    if let Some((_, name)) = python_value(path) {
        if name == "JsonValue" {
            let classes = ["PyBool", "PyInt", "PyFloat", "PyString", "PyList", "PyDict"];
            let matches =
                classes.map(|ty| format!("given.is_exact_instance_of::<pyo3::types::{ty}>()"));
            return format!("given.is_none() || {}", matches.join(" || "));
        }
        let key = name.to_lowercase();
        return format!("given.get_type().is(&class_{key}(given.py())?)");
    }

    let class = match rust.rsplit_once("::") {
        Some((module, name)) => format!("super::{module}::python::{name}"),
        None => rust,
    };
    format!("given.cast::<super::{class}>().is_ok()")
}
