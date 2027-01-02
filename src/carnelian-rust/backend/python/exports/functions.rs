//! Public signatures for functions called from Python.

use crate::backend::python::exports::declarations::Interface;
use crate::backend::python::exports::names::outside;
use crate::backend::python::handed::{placing, Facts};
use crate::form::rust::{PyFunction, PyParam, Way};
use crate::homes::{may_move, name_of, Home, Reach};
use crate::layout;
use crate::program::{Function, Mode, Param};
use crate::types::{short, Type};

impl Interface<'_> {
    /// A callable with the same Rust name and error cases as its declaration.
    pub(super) fn function(&self, one: &Function, owner: Option<&str>) -> PyFunction {
        let full = name_of(&one.name, owner);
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

        PyFunction {
            name: one.name.clone(),
            wrapper: format!("call_{}", one.name),
            doc: one.doc.clone(),
            rust: if owner.is_some() {
                layout::method_name(&one.name)
            } else {
                layout::name(&one.name)
            },
            method_kind: one.method_kind,
            on_handle: false,
            changes: one.receiver == Some(Mode::Mutable),
            releases: detached.is_some(),
            detached,
            buffers: match owner {
                Some(_) => crate::program::Buffers::method(one),
                None => self.program.buffers.get(&full).cloned(),
            },
            gives_itself: one.gives_itself,

            on_place: None,
            params: self.parameters(one, &full),
            gives: gives.clone(),
            gives_own: home == Home::Own,
            returns_handle: home == Home::Shared && collection(gives),
            gives_rust: outside(gives, home),
            handle: handle(gives, home),
            raises,
            raises_as: raises_as.map(str::to_owned),
            span: one.span,
        }
    }

    /// The parameters of a function, each as its Rust signature takes it.
    fn parameters(&self, one: &Function, called: &str) -> Vec<PyParam> {
        let first = usize::from(one.receiver.is_some());
        let is_handed = |name: &str| self.program.needs.hands_over(short(name));
        let reach = Reach::new(self.program);

        let params = one.params.iter().enumerate().map(|(at, param)| {
            let at = at + first;
            let facts = Facts {
                is_handed: &is_handed,
                is_anywhere: self.program.takes_anywhere(called, at, &param.ty),
                moves: may_move(self.program, &reach, called, at, &param.ty),
            };
            let way = placing(param, facts).map_or_else(|| passing(param), Way::Placed);
            self.parameter(param, way)
        });
        params.collect()
    }

    /// A function parameter or a field that Python may supply to a constructor.
    pub(super) fn parameter(&self, one: &Param, way: Way) -> PyParam {
        let is_own = one.mode == Mode::Take || way.is_placed();
        let home = if is_own { Home::Own } else { Home::Shared };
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
            is_public: true,
            is_hidden: false,
        }
    }
}

/// The pointer for an object that a function gives as plain data.
fn handle(gives: &Type, home: Home) -> Option<String> {
    let is_data = home == Home::Own && matches!(gives.bare(), Type::Class(..));
    is_data.then(|| outside(gives.bare(), Home::Shared))
}

/// Whether the type itself is a collection that lives behind a shared handle.
fn collection(ty: &Type) -> bool {
    matches!(ty, Type::List(_) | Type::Dict(..) | Type::Set(_))
}

/// The way the Rust signature accepts one Python argument.
fn passing(one: &Param) -> Way {
    match (one.mode, &one.ty) {
        (Mode::Mutable, Type::List(_)) => Way::ChangedList,
        (Mode::Mutable, Type::Dict(..)) => Way::ChangedDict,
        (Mode::Mutable, Type::Set(_)) => Way::ChangedSet,
        (Mode::Mutable, Type::Class(..)) if one.is_view => Way::ChangedObject,
        (Mode::Read, Type::Str) if one.default.is_none() => Way::Text,
        (Mode::Take, ty) if ty.can_be_own() => Way::Value,
        _ if one.ty.is_plain() => Way::Value,
        _ => Way::Look,
    }
}
