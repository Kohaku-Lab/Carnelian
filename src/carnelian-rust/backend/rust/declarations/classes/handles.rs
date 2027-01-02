//! A class's Rust data and the handle shared by its callers.

use crate::backend::rust::declarations::classes::written::{
    default_new, from_fields, has_lower_type_param,
};
use crate::backend::rust::declarations::functions::{function, head};
use crate::backend::rust::text::Rust;
use crate::form::rust::{Function, Struct};
use crate::layout::has_upper;

/// The data constructor uses a handle when the initializer calls methods on `self`.
pub fn data(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    if has_lower_type_param(args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }
    out.line(0, &format!("impl{generics} {}{args} {{", one.data), origin);

    match &one.maker {
        Some(maker) if one.makes_data => function(out, 1, maker),
        Some(maker) => maker_of_data(out, one, maker),
        None => default_new(out, one),
    }

    if one.ordered_fields {
        from_fields(out, one, |fields| one.filled("Self", fields));
    }

    // What a method does is with the data, for an object that stands anywhere.
    let contracts = one.abilities.contracts.iter().flat_map(|(_, methods)| methods);
    for method in one.methods.iter().chain(contracts) {
        let Some(this) = method.anywhere.clone() else { continue };
        let params = std::iter::once(this).chain(method.params.iter().cloned()).collect();
        out.line(0, "", None);
        function(out, 1, &Function { receiver: None, params, ..method.clone() });
    }
    out.line(0, "}\n", origin);
}

/// The method of a pointer, which only hands that on.
pub fn passes_on(out: &mut Rust, one: &Struct, method: &Function) {
    let origin = Some(method.span);
    let names = method.params.iter().map(|param| param.name.as_str());
    let args = std::iter::once("self").chain(names).collect::<Vec<_>>().join(", ");
    let mut head_of = method.clone();
    head_of.params.iter_mut().for_each(|param| param.mutable = false);

    if method.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(&head_of)), origin);
    out.line(2, &format!("{}::{}({args})", one.data, method.name), origin);
    out.line(1, "}", origin);
}

/// A handle built from the data that a custom initializer returns.
pub fn from_data(out: &mut Rust, one: &Struct, maker: &Function) {
    let origin = Some(one.span);
    let names = maker.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    let call = format!("{}::new({})", one.data, names.join(", "));
    let body =
        if maker.raises { format!("{call}.map(Self::from)") } else { format!("{call}.into()") };
    if maker.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(maker)), origin);
    out.line(2, &body, origin);
    out.line(1, "}", origin);
}

/// Makes the data by the initializer of the handle, which it then leaves.
fn maker_of_data(out: &mut Rust, one: &Struct, maker: &Function) {
    let origin = Some(one.span);
    let names = maker.params.iter().map(|p| p.name.as_str()).collect::<Vec<_>>();
    let call = format!("{}::new({})", one.name, names.join(", "));
    let mut signature = maker.clone();
    signature.body.clear();
    if maker.has_upper {
        out.line(1, "#[allow(non_snake_case)]", origin);
    }
    out.line(1, &format!("{} {{", head(&signature)), origin);

    let take = |object: &str| {
        let object = match one.is_open {
            true => format!(
                "crn::kin::of::<{}>({object}).expect(\"a new object is of this class\")",
                one.exact
            ),
            false => object.to_owned(),
        };

        let last = "expect(\"the new object is shared\")";
        match one.owns_parts {
            true => format!("crn::own::alone({object}.0).{last}"),
            _ => format!("crn::alone({object}.0).{last}"),
        }
    };

    let body =
        if maker.raises { format!("{call}.map(|object| {})", take("object")) } else { take(&call) };
    out.line(2, &body, origin);
    out.line(1, "}", origin);
}

/// A handle uses the same parameters and the same errors as the data constructor.
pub fn new(out: &mut Rust, one: &Struct) {
    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    let mut params = Vec::new();
    let mut args = Vec::new();
    for field in one.fields.iter().filter(|one| one.value.is_none()) {
        params.push(format!("{}: {}", field.local, field.ty));
        args.push(field.local.as_str());
    }

    if args.iter().any(|name| has_upper(name)) {
        line(1, "#[allow(non_snake_case)]");
    }
    line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")));
    line(2, &format!("{}::new({}).into()", one.data, args.join(", ")));
    line(1, "}");
}
