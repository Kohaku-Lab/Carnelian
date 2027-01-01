//! What goes into the call: the lines before it and after it, and each argument.

use crate::backend::python::conversions;
use crate::backend::python::functions::calling::{free, now};
use crate::backend::python::functions::identity;
use crate::backend::python::functions::params::given;
use crate::backend::python::handed;
use crate::form::rust::{OnPlace, PyFunction, PyParam, Way};
use crate::program::{MethodKind, Passing};
use crate::types::Type;

/// The lines before the call, which get what can be changed, and those that give it back.
pub fn around(one: &PyFunction) -> (Vec<String>, Vec<String>) {
    let (mut before, mut after) = (Vec::new(), Vec::new());
    let me = free(one, "me");

    let tracks = identity::tracks(one);
    if tracks {
        let objects = free(one, "objects");
        before.push(format!("let mut {objects} = crn::Objects::default();"));
    }
    conversions::prepare(one, &mut before, &mut after);
    if tracks {
        identity::prepare(one, &mut before, &mut after);
    }

    // What can be changed.
    if one.on_handle {
        before.push(match &one.on_place {
            Some(how) => handed::receiver(how, &me, "self.value"),
            None => format!("let {me} = &self.value;"),
        });
    } else if one.changes {
        before.push(format!("let {me} = self.changed()?;"));
    }

    for (i, param) in one.params.iter().enumerate() {
        if !param.way.is_placed() && !conversions::borrows(one, i) {
            argument(one, param, &mut before, &mut after);
        }
    }
    handed::placed(one, &mut before);
    (before, after)
}

/// Preparation and writeback for a parameter not read by the identity table.
fn argument(one: &PyFunction, param: &PyParam, before: &mut Vec<String>, after: &mut Vec<String>) {
    if (identity::many(&one.params) || identity::tracks(one) && param.way.is_changed())
        && identity::count(&param.ty) != 0
    {
        return;
    }

    let (name, now) = (&param.name, now(one, param));
    let ty = &param.rust;
    match param.passing {
            Passing::Args => before.push(format!("let {name}: {ty} = crn::FromPython::from_python({name}.as_any())?;")),
            Passing::Options => before.push(format!("let {name}: {ty} = match {name} {{ Some(d) => crn::FromPython::from_python(d.as_any())?, None => carnelian_std::Dict::new() }};")),
            _ => {}
        }

    match param.way {
        Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
            let shared = !one.releases || one.detached.is_some();
            let change = if shared { "" } else { "mut " };
            before.push(format!("let {change}{now} = crn::changing::<{ty}>({name})?;"));

            let kind = match param.way {
                Way::ChangedList => "list",
                Way::ChangedDict => "dict",
                _ => "set",
            };
            let read = if shared { ".borrow()" } else { "" };
            after.push(format!("crn::{kind}_changed({name}, &{now}{read})?;"));
        }
        _ => {}
    }
}

/// An argument in that call.
pub fn passed(one: &PyFunction, param: &PyParam) -> String {
    let releases = one.releases && one.detached.is_none();
    match param.way {
        Way::Placed(how) => handed::argument(one, param, how),
        Way::Value => given(param),

        Way::Look if param.is_view && !releases => format!("&{}.borrow()", given(param)),
        Way::Look
            if releases
                && !param.is_view
                && matches!(param.ty, Type::List(_) | Type::Dict(..) | Type::Set(_)) =>
        {
            format!("&crn::held({})", given(param))
        }
        Way::Look => format!("&{}", given(param)),

        Way::Text => param.name.clone(),
        Way::ChangedObject => format!("&mut {}.borrow_mut()", param.name),

        Way::ChangedList | Way::ChangedDict | Way::ChangedSet => {
            let temp = now(one, param);
            match (releases, param.is_view) {
                (true, false) => temp,
                (false, true) => format!("&mut {temp}.borrow_mut()"),
                (false, false) => format!("&{temp}"),
                _ => format!("&mut {temp}"),
            }
        }
    }
}

/// The call of the function in Rust.
pub fn call(one: &PyFunction, class: Option<&str>) -> String {
    let mut args: Vec<String> = one.params.iter().map(|param| passed(one, param)).collect();
    if let (true, Some(OnPlace::Anywhere(data))) = (one.on_handle, &one.on_place) {
        args.insert(0, format!("&*{}", free(one, "me")));
        return format!("super::{data}::{}({})", one.rust, args.join(", "));
    }
    let args = args.join(", ");

    let of = match (class, one.method_kind, one.changes) {
        (None, _, _) => "super::".to_owned(),
        (Some(class), MethodKind::Static | MethodKind::Class, _) => format!("super::{class}::"),
        (Some(_), MethodKind::Instance | MethodKind::Property, _)
            if one.on_handle || one.changes =>
        {
            format!("{}.", free(one, "me"))
        }
        (Some(_), MethodKind::Instance | MethodKind::Property, _) => "self.value.".to_owned(),
    };
    format!("{of}{}({args})", one.rust)
}
