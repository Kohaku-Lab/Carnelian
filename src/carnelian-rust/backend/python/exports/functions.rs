//! Public signatures for functions called from Python.

use crate::backend::python::exports::declarations::Interface;
use crate::backend::python::exports::names::outside;
use crate::form::rust::{Owns, PyFunction, PyParam, Way};
use crate::homes::Home;
use crate::layout;
use crate::program::{Function, Keeps, Mode, Param};
use crate::types::Type;

impl Interface<'_> {
    /// A callable with the same Rust name and error cases as its declaration.
    pub(super) fn function(&self, one: &Function, owner: Option<&str>) -> PyFunction {
        let full = owner.map_or_else(|| one.name.clone(), |c| format!("{c}.{}", one.name));
        let cases = self.errors.cases(&full);
        let raises = if cases.is_empty() {
            one.raises.iter().map(|e| layout::case_name(e)).collect()
        } else {
            cases.iter().map(|(_, case)| case.clone()).collect()
        };
        let raises_as = self.errors.lookup(&full).filter(|_| one.raises.len() > 1);

        let detached = owner.is_none().then(|| self.detached.get(&one.name).copied()).flatten();
        let gives = one.gives_own.as_deref().unwrap_or(&one.gives);
        let home = if one.gives_own.is_some() { Home::Own } else { Home::Shared };
        let owns = match one.keeps {
            Keeps::Nothing => Owns::All,
            Keeps::Inside => Owns::Outside,
            Keeps::Itself => Owns::Nothing,
        };

        PyFunction {
            name: one.name.clone(),
            doc: one.doc.clone(),
            rust: if owner.is_some() {
                layout::method_name(&one.name)
            } else {
                layout::name(&one.name)
            },
            method_kind: one.method_kind,
            local: false,
            changes: one.receiver == Some(Mode::Mutable),
            meets_itself: false,
            releases: detached.is_some() || owner.is_none() && scalar_call(one),
            detached,
            gives_itself: one.gives_itself,

            params: one.params.iter().map(|p| self.parameter(p, passing(p))).collect(),
            gives: gives.clone(),
            returns_handle: home == Home::Shared && collection(gives),
            gives_rust: outside(gives, home),
            kept: None,
            owns,
            raises,
            raises_as: raises_as.map(str::to_owned),
            span: one.span,
        }
    }

    /// A function parameter or a field that Python may supply to a constructor.
    pub(super) fn parameter(&self, one: &Param, way: Way) -> PyParam {
        let home = if one.mode == Mode::Take { Home::Own } else { Home::Shared };
        let rust = outside(&one.ty, home);
        PyParam {
            passing: one.passing,
            name: layout::name(&one.name),
            written: one.name.clone(),
            ty: one.ty.clone(),
            rust,
            way,
            is_view: one.is_view,

            default: self.default(one, way),
            meets: Vec::new(),
            is_public: true,
            is_hidden: false,
        }
    }
}

/// Whether the type itself is a collection that lives behind a shared handle.
fn collection(ty: &Type) -> bool {
    matches!(ty, Type::List(_) | Type::Dict(..) | Type::Set(_))
}

/// A scalar boundary that needs no conversion to a private collection representation.
fn scalar_call(one: &Function) -> bool {
    let object = |ty: &Type| collection(ty) || matches!(ty, Type::Class(..) | Type::Enum(_));
    one.releases == Some(true)
        && !one.gives.has(&object)
        && !one.params.iter().any(|arg| arg.ty.has(&object))
}

/// The way the Rust signature accepts one Python argument.
fn passing(one: &Param) -> Way {
    match (one.mode, &one.ty) {
        (Mode::Mutable, Type::List(_)) => Way::ChangedList,
        (Mode::Mutable, Type::Dict(..)) => Way::ChangedDict,
        (Mode::Mutable, Type::Set(_)) => Way::ChangedSet,
        (Mode::Read, Type::Str) if one.default.is_none() => Way::Text,
        (Mode::Take, _) => Way::Value,
        _ if one.ty.is_plain() => Way::Value,
        _ => Way::Look,
    }
}
