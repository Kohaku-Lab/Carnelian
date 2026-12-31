//! The parts of a Python call that may encounter one container twice.

use crate::backend::python::functions::calling::{free, now};
use crate::form::rust::{Binding, PyFunction, PyParam, Way};
use crate::program::Passing;
use crate::types::Type;

/// How many handles may occur in a value, up to the first possible repetition.
pub fn count(ty: &Type) -> usize {
    match ty {
        ty if ty.has_own_parts() => 0,
        Type::Maybe(inner) | Type::Own(inner) => count(inner),
        Type::Tuple(parts) => parts.iter().map(count).sum(),
        Type::List(inner) | Type::Dict(_, inner) => 1 + count(inner),
        Type::Set(_) => 1,
        _ => 0,
    }
}

/// Whether more than one container can cross the boundary in these values.
pub fn many(fields: &[PyParam]) -> bool {
    let fields = fields.iter().filter(|field| !field.way.is_placed());
    fields.map(|field| count(&field.ty)).sum::<usize>() > 1
}

/// Whether either direction of a call needs to recognize a repeated handle.
pub fn tracks(one: &PyFunction) -> bool {
    let n = count(&one.gives);
    many(&one.params) || n > 1 || n == 1 && one.params.iter().any(|p| p.way.is_changed())
}

/// Whether the module contains any such calls or fields.
pub fn needed(one: &Binding) -> bool {
    one.all_functions().any(tracks)
        || one.classes.iter().any(|class| many(&class.fields))
        || one.enums.iter().flat_map(|e| &e.variants).any(|v| many(&v.fields))
}

/// A path through the static type to the handles that have identity.
pub fn route(ty: &Type) -> String {
    path(ty, false, false)
}

/// The outer layer of an argument or result, with the ownership of its signature.
fn path(ty: &Type, owned: bool, view: bool) -> String {
    match ty {
        Type::Maybe(item) if count(item) != 0 => {
            format!("crn::Optional({})", path(item, owned, view))
        }
        Type::Tuple(parts) if count(ty) != 0 => {
            let all = parts.iter().map(|p| route(p) + ",").collect::<String>();
            format!("({all})")
        }

        Type::Own(inner) => contents(inner),
        Type::List(_) | Type::Dict(..) | Type::Set(_) if owned => contents(ty),
        Type::List(_) | Type::Dict(..) | Type::Set(_) => {
            format!("crn::Link({}, {view})", contents(ty))
        }
        _ => "crn::Leaf".to_owned(),
    }
}

/// The route inside a collection whose outer layer is already accounted for.
fn contents(ty: &Type) -> String {
    match ty {
        Type::List(item) if count(item) != 0 => format!("crn::Rows({})", route(item)),
        Type::Dict(_, item) if count(item) != 0 => format!("crn::Entries({})", route(item)),
        Type::Maybe(item) => format!("crn::Optional({})", contents(item)),
        _ => "crn::Leaf".to_owned(),
    }
}

/// An argument whose conversion waits until the call has a table.
pub fn later(param: &PyParam) -> bool {
    param.is_given() && count(&param.ty) > 0
}

/// The arguments to a class or enum constructor, and what it reads before making the value.
pub fn fields(parts: &[PyParam]) -> (String, Vec<String>) {
    let delayed = many(parts);
    let args = parts.iter().map(|p| super::params::taken(p, delayed));
    if !delayed {
        return (args.collect::<Vec<_>>().join(", "), Vec::new());
    }

    let mut py = String::from("py");
    let mut objects = String::from("objects");
    for name in [&mut py, &mut objects] {
        while parts.iter().any(|p| p.name == *name) {
            name.push('_');
        }
    }
    let token = format!("{py}: pyo3::Python<'_>");
    let params = std::iter::once(token).chain(args).collect::<Vec<_>>().join(", ");

    let mut prepare = vec![format!("let mut {objects} = crn::Objects::default();")];
    for part in parts.iter().filter(|p| later(p)) {
        let (name, path) = (&part.name, route(&part.ty));
        prepare.push(format!("let {name} = {name}.given({py}, &mut {objects}, {path})?;"));
    }
    (params, prepare)
}

/// The conversion of one field with an independent Python lifetime.
pub fn property(field: &PyParam, name: &str) -> String {
    if !many(std::slice::from_ref(field)) {
        return format!("{name}.to_python(py, crn::Owns::Nothing)");
    }
    let route = route(&field.ty);
    format!("crn::Route::write(&{route}, &{name}, py, &mut crn::Objects::default(), crn::Owns::Nothing)")
}

/// Checks that nothing that changes is given twice in a binding without shared handles.
pub fn check_arguments(before: &mut Vec<String>, params: &[PyParam], itself: &str) {
    for param in params {
        for other in &param.meets {
            let other = if other == "self" { itself } else { other };
            let object = match param.passing {
                Passing::Options => format!("{}.map(|d| d.as_any().as_unbound())", param.name),
                _ if param.is_given() => format!("{}.object()", param.name),
                _ => format!("Some({}.as_any().as_unbound())", param.name),
            };
            before.push(format!("crn::apart({object}, {other}.as_ptr())?;"));
        }
    }
}

/// The conversions of the arguments that share one table.
pub fn prepare(one: &PyFunction, before: &mut Vec<String>, after: &mut Vec<String>) {
    let objects = free(one, "objects");
    let py = free(one, "py");
    before.push(format!("let mut {objects} = crn::Objects::default();"));
    let delayed = many(&one.params);
    for p in one.params.iter().filter(|p| (delayed || p.way.is_changed()) && count(&p.ty) > 0) {
        let (name, ty) = (&p.name, &p.rust);
        let path = path(&p.ty, p.way == Way::Value, p.is_view);
        let local = now(one, p);
        let read = |arg: &str, changes: bool| {
            format!("crn::Route::read(&{path}, {arg}.as_any(), &mut {objects}, {changes})?")
        };

        if p.way.is_changed() {
            let kind = match p.ty {
                Type::List(_) => "list",
                Type::Dict(..) => "dict",
                _ => "set",
            };

            before.push(format!("let {local}: {ty} = {};", read(name, true)));
            after.push(format!("if {objects}.first({name}.as_any()) {{ crn::{kind}_changed({name}, &{local}.borrow())?; }}"));
        } else if later(p) {
            before.push(format!("let {name} = {name}.given({py}, &mut {objects}, {path})?;"));
        } else if p.passing == Passing::Args {
            before.push(format!("let {name}: {ty} = {};", read(name, false)));
        } else if p.passing == Passing::Options {
            let from = read("d", false);
            before.push(format!("let {name}: {ty} = match {name} {{ Some(d) => {from}, None => Default::default() }};"));
        }
    }
}

/// A result with one Python object per shared container.
pub fn result(one: &PyFunction, ran: &str, py: &str) -> String {
    let path = path(&one.gives, !one.returns_handle, false);
    let objects = free(one, "objects");
    let owns = format!("crn::Owns::{:?}", one.owns);
    format!("crn::Route::write(&{path}, &{ran}?, {py}, &mut {objects}, {owns})")
}
