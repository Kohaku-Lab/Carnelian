//! Native Python conversions for exported standard library values.

use std::collections::BTreeSet;

use crate::backend::python::template::filled;
use crate::backend::rust::Rust;
use crate::form::rust::Binding;
use crate::stdlib::python_value;
use crate::types::Type;

/// The standard classes that occur at any depth in a signature.
pub(super) fn support(out: &mut Rust, one: &Binding, members: &[Type]) {
    let mut needed = BTreeSet::new();
    for ty in one.types().chain(members) {
        ty.mapped(&mut |ty| {
            match &ty {
                Type::Class(name, _) => {
                    needed.insert(name.path.clone());
                }
                Type::Enum(one) => {
                    needed.insert(one.name.clone());
                }
                _ => {}
            }
            ty
        });
    }

    for path in needed {
        if let Some((module, name)) = python_value(&path) {
            if name == "JsonValue" {
                out.line(0, "", None);
                let json = include_str!("../sources/standard/json.rs");
                let path = format!("super::{path}");
                out.line(2, &filled(json, &[("DATA", &format!("super::{path}"))]), None);
            } else {
                class(out, &path, module, name);
            }
        }
    }
}

/// The checked native conversion of one standard class and its data.
fn class(out: &mut Rust, path: &str, module: &str, name: &str) {
    let key = name.to_lowercase();
    let source = match key.as_str() {
        "date" => include_str!("../sources/standard/date.rs"),
        "datetime" => include_str!("../sources/standard/datetime.rs"),
        "timedelta" => include_str!("../sources/standard/timedelta.rs"),
        "decimal" => include_str!("../sources/standard/decimal.rs"),
        "uuid" => include_str!("../sources/standard/uuid.rs"),
        _ => return,
    };

    let path = format!("super::{path}");
    let places: &[(&str, &str)] = &[
        ("MODULE", module),
        ("MODULE_PATH", &format!("super::{}", path.rsplit_once("::").unwrap().0)),
        ("NAME", name),
        ("DATA", &format!("super::{path}")),
        ("HANDLE", &format!("super::{path}Ref")),
        ("CLASS", &format!("class_{key}")),
        ("READ", &format!("read_{key}")),
        ("WRITE", &format!("write_{key}")),
    ];

    for source in [source, include_str!("../sources/standard/value.rs")] {
        out.line(0, "", None);
        out.line(2, &filled(source, places), None);
    }
}
