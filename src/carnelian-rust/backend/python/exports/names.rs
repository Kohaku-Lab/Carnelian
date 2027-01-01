//! Names of types and constants seen from the Python submodule.

use std::collections::BTreeSet;

use crate::form::rust::{Binding, PyConst, PyNear};
use crate::homes::Home;
use crate::layout;
use crate::program::{is_public, Const, Program};
use crate::types::{short, Type};

/// A value's Rust type relative to the Python module, with the prescribed storage at each layer.
pub fn outside(ty: &Type, home: Home) -> String {
    let part = |inner| outside(inner, Home::Shared);
    let inside = match ty {
        Type::Own(inner) => return outside(inner, Home::Own),
        Type::Class(..) | Type::Enum(_) | Type::Distinct(..) => {
            return format!("super::{}", layout::rust(ty, home));
        }

        Type::Maybe(inner) if home == Home::Own => {
            return format!("Option<{}>", outside(inner, home));
        }
        Type::Maybe(inner) => return format!("Option<{}>", part(inner)),
        Type::Tuple(parts) => {
            let parts = parts.iter().map(|p| part(p) + ",").collect::<String>();
            return format!("({parts})");
        }

        Type::List(item) => format!("Vec<{}>", part(item)),
        Type::Set(item) => format!("carnelian_std::Set<{}>", part(item)),
        Type::Dict(key, item) => format!("carnelian_std::Dict<{}, {}>", part(key), part(item)),
        _ => return layout::rust(ty, home),
    };

    if home == Home::Shared {
        layout::shared(&inside)
    } else {
        inside
    }
}

/// The public constants of a class or enum.
pub fn constants(owner: &str, values: &[Const]) -> Vec<PyConst> {
    values
        .iter()
        .filter(|c| is_public(&c.name))
        .map(|one| {
            let mut member = layout::const_name(&one.name);
            if !one.value.is_static_value() {
                member.push_str("()");
            }
            let value = format!("super::{owner}::{member}");
            let ty = one.value.ty.clone();

            let rust_expr = match ty {
                Type::Str => {
                    format!("Ok(pyo3::types::PyString::new(py, {value}).into_any().unbind())")
                }
                Type::Bytes => {
                    format!("Ok(pyo3::types::PyBytes::new(py, {value}).into_any().unbind())")
                }
                _ => format!("{value}.to_python(py, crn::Owns::Nothing)"),
            };
            PyConst { python: one.name.clone(), rust_expr, ty, span: one.span }
        })
        .collect()
}

/// Bindings from other files that define the argument and result types of this file.
pub fn imported(program: &Program) -> Vec<PyNear> {
    let classes = program.others.iter().filter(|c| c.is_python);
    let classes = classes.map(|c| {
        let data = (!c.is_error).then(|| format!("super::{}", layout::data_name(&c.name)));
        let is_handed = !c.is_error && program.needs.hands_over(short(&c.name));
        (layout::handle_name(&c.name), data, (c.is_error, is_handed, false))
    });
    let enums = program.other_enums.iter().filter(|e| e.is_python);
    let enums = enums
        .map(|e| (layout::type_name(&e.name), None, (false, false, program.goes_deep(&e.name))));

    classes
        .chain(enums)
        .filter_map(|(name, data, (is_error, is_handed, is_deep))| {
            let rust = format!("super::{name}");
            let (file, _) = rust.rsplit_once("::")?;
            let binding = format!("{file}::python");
            Some(PyNear { binding, rust, data, is_error, is_handed, is_deep })
        })
        .collect()
}

/// The traits needed by the public methods.
pub fn traits(program: &Program) -> Vec<String> {
    let classes = program.classes.iter().filter(|c| c.is_python).map(|c| &c.kept);
    let enums = program.enums.iter().filter(|e| e.is_python).map(|e| &e.kept);
    let names = classes.chain(enums).flatten().map(|name| layout::type_name(name));
    names.collect::<BTreeSet<_>>().into_iter().map(|name| format!("super::{name}")).collect()
}

/// Distinct scalars among the public types, at any depth.
pub fn scalars(binding: &Binding) -> Vec<String> {
    let mut names = BTreeSet::new();
    for ty in binding.types() {
        ty.mapped(&mut |t| {
            if matches!(t, Type::Distinct(..)) {
                names.insert(outside(&t, Home::Value));
            }
            t
        });
    }
    names.into_iter().collect()
}
