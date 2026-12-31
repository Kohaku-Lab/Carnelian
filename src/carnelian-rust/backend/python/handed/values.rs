//! The values and keys that stand among things of their own.

use std::collections::BTreeSet;

use crate::backend::python::exports::outside;
use crate::backend::python::handed::has_parts;
use crate::backend::python::template::filled;
use crate::backend::rust::Rust;
use crate::form::rust::Binding;
use crate::homes::Home;
use crate::types::Type;

/// A value among such things.
const VALUE: &str = include_str!("../sources/handed/value.rs");
/// A key for such things.
const KEY: &str = include_str!("../sources/handed/key.rs");

/// Writes how the values and keys go over that stand among such things.
pub fn values(out: &mut Rust, one: &Binding) {
    let mut found = Values::default();
    let params = one.all_functions().flat_map(|one| &one.params).filter(|p| p.way.is_placed());
    let fields = one.classes.iter().flat_map(|class| &class.fields);
    for param in params.chain(fields.filter(|field| matches!(field.ty, Type::Own(_)))) {
        found.inside(param.ty.held());
    }
    let gives = one.all_functions().map(|one| &one.gives);
    gives.filter(|ty| has_parts(ty)).for_each(|ty| found.inside(ty));

    for (source, all) in [(VALUE, found.values), (KEY, found.keys)] {
        for ty in all {
            out.line(0, "", None);
            out.line(1, &filled(source, &[("TYPE", &ty)]), None);
        }
    }
}

/// The Rust types that go over as values, and as keys.
#[derive(Default)]
struct Values {
    values: BTreeSet<String>,
    keys: BTreeSet<String>,
}

impl Values {
    /// Notes those in something that is owned.
    fn inside(&mut self, ty: &Type) {
        match ty {
            Type::List(item) => self.part(item),
            // What may be missing stands there itself, too.
            Type::Maybe(item) => self.inside(item.held()),
            Type::Dict(key, item) => {
                self.keys.insert(outside(key, Home::Shared));
                self.part(item);
            }

            Type::Class(..) => {}
            ty => {
                self.values.insert(outside(ty, Home::Own));
            }
        }
    }

    /// Notes one that stands there itself, or by its pointer.
    fn part(&mut self, ty: &Type) {
        match ty {
            Type::Own(inner) => self.inside(inner),
            Type::Maybe(inner) => self.part(inner),
            ty => {
                self.values.insert(outside(ty, Home::Shared));
            }
        }
    }
}
