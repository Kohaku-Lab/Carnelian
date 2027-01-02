//! Classes and errors.

use crate::backend::rust::declarations::classes::recursive;
use crate::backend::rust::declarations::consts::{lazy_static, local_static};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Const, Function, Struct};
use crate::layout::{allow_names, has_upper, is_lower_type};

/// Writes a struct and its `new`.
pub fn class(out: &mut Rust, one: &Struct) {
    holds(out, one);
    let has_constructor = !one.is_shared || one.public || one.maker.is_some();
    if has_constructor || !one.methods.is_empty() || !one.consts.is_empty() {
        implementation(out, one, has_constructor);
    }
    default_impl(out, one);
    recursive::impls(out, one);
}

/// The constructors, methods and constants provided by a class.
fn implementation(out: &mut Rust, one: &Struct, has_constructor: bool) {
    let origin = Some(one.span);
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    if has_lower_type_param(&one.abilities.args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }
    out.line(0, &format!("impl{generics} {}{args} {{", one.name), origin);
    if has_constructor && one.is_shared && one.maker.is_none() {
        super::handles::new(out, one);
    }

    class_consts(out, &one.written, &one.consts);
    if !one.is_shared && one.maker.is_none() {
        default_new(out, one);
    }

    if one.ordered_fields && has_constructor {
        from_fields(out, one, |fields| made(one, fields));
    }

    if let Some(maker) = &one.maker {
        if one.makes_data {
            super::handles::from_data(out, one, maker);
        } else {
            function(out, 1, maker);
        }
    }

    // What an object does itself stands with the handle that is only for this class.
    // One with open types cannot be asked for, and stands with both.
    let is_itself = |method: &&Function| one.is_open && method.receiver.is_some();
    let itself: Vec<_> = one.methods.iter().filter(is_itself).collect();
    let is_there = |method: &&Function| !is_itself(method) || !method.generics.is_empty();
    let others: Vec<_> = one.methods.iter().filter(is_there).collect();

    if !itself.is_empty() {
        bodies(out, one, &others, false);
        out.line(0, "}\n", origin);
        out.line(0, &format!("impl {} {{", one.exact), origin);
        bodies(out, one, &itself, true);
        return out.line(0, "}", origin);
    }

    bodies(out, one, &others, false);
    out.line(0, "}", origin);
}

/// The methods of a handle, with a line between them. `starts` says that nothing is before them.
fn bodies(out: &mut Rust, one: &Struct, methods: &[&Function], starts: bool) {
    let asked: Vec<_> = one.families.iter().flat_map(|family| &family.methods).collect();
    let asked = |of: &Function| asked.iter().any(|one| one.function.name == of.name);

    for (at, method) in methods.iter().copied().enumerate() {
        if at > 0 || !starts {
            out.line(0, "", None);
        }

        match method.anywhere {
            Some(_) => super::handles::passes_on(out, one, method),
            // What the family asks for is used by that.
            None if asked(method) => {
                function(out, 1, &Function { is_spare: false, ..method.clone() })
            }
            None => function(out, 1, method),
        }
    }
}

/// What says that the fields from above stand beside the others, for those who write or read them all.
const FLATTENED: [(&[&str], &str); 2] = [
    (&["serde::Serialize", "serde::Deserialize"], "#[serde(flatten)]"),
    (&["clap::Parser", "clap::Args"], "#[command(flatten)]"),
];

/// Writes what an object holds, behind the type that everybody who has it shares, if they do.
fn holds(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let derive =
        one.can.iter().filter(|name| name.as_str() != "PartialEq" || !recursive::compares(one));
    let traits = derive.cloned().collect::<Vec<_>>().join(", ");

    out.line(0, &format!("#[derive({traits})]"), origin);
    if one.own_fields().iter().any(|field| has_upper(&field.name)) {
        out.line(0, "#[allow(non_snake_case)]", origin);
    }
    if is_lower_type(&one.data) || has_lower_type_param(&one.abilities.args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }

    let holds = &one.abilities.holds;
    let word = if one.public { "pub " } else { "pub(crate) " };
    out.line(0, &format!("{word}struct {}{holds} {{", one.data), origin);
    members(out, one);
    out.line(0, "}\n", origin);

    if one.is_shared {
        handle(out, one);
        super::handles::data(out, one);
    }
}

/// Writes the part that an object has from the class above, and its own fields.
fn members(out: &mut Rust, one: &Struct) {
    if let Some(above) = one.above.first() {
        let is_for = |of: &[&str]| one.can.iter().any(|can| of.contains(&can.as_str()));
        for (_, line) in FLATTENED.iter().filter(|(of, _)| is_for(of)) {
            out.line(1, line, Some(one.span));
        }
        let word = if above.public { "pub " } else { "pub(crate) " };
        let text = format!("{word}{}: {},", above.name, above.ty);
        out.line(1, &text, Some(one.span));
    }

    for field in one.own_fields() {
        // A class below in another file makes this part, too.
        let word = match public(field.public) {
            "" if one.is_extended => "pub(crate) ",
            word => word,
        };
        let text = format!("{word}{}: {},", field.name, field.ty);
        out.line(1, &text, Some(field.span));
    }
}

/// Writes the type that everybody who has an object holds: a pointer to what is in it.
fn handle(out: &mut Rust, one: &Struct) {
    let (name, data, args) = (&one.exact, &one.data, &one.abilities.args);
    let word = if one.public { "pub " } else { "pub(crate) " };
    if is_lower_type(name) || has_lower_type_param(args) {
        out.line(0, "#[allow(non_camel_case_types)]", Some(one.span));
    }
    let handle = crate::backend::rust::helpers::handle_name(one);
    out.line(
        0,
        &format!("{word}type {name}{args} = crn::{handle}<{data}{args}>;\n"),
        Some(one.span),
    );
}

/// An object with these fields.
fn made(one: &Struct, fields: &[String]) -> String {
    match one.is_shared {
        true => format!("Self::from({})", one.filled(&one.data, fields)),
        false => one.filled("Self", fields),
    }
}

/// Writes `impl Default` when every public field of `one` has a default value.
fn default_impl(out: &mut Rust, one: &Struct) {
    let Some(defaults) = &one.defaults else { return };
    let values: Vec<String> = defaults.iter().map(|one| value(one, 0)).collect();
    let new = if one.ordered_fields { "__from_fields" } else { "new" };
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    let name = &one.data;

    let mut line = |depth, text: &str| out.line(depth, text, Some(one.span));
    if has_lower_type_param(args) {
        line(0, "#[allow(non_camel_case_types)]");
    }
    line(0, &format!("\nimpl{generics} Default for {name}{args} {{"));
    line(1, "fn default() -> Self {");
    line(2, &format!("Self::{new}({})", values.join(", ")));
    line(1, "}");
    line(0, "}");

    // Any other handle has it from the pointer.
    if one.is_open {
        line(0, &format!("\nimpl Default for {} {{", one.name));
        line(1, &format!("fn default() -> Self {{ {name}::default().into() }}"));
        line(0, "}");
    }
}

/// Writes the generated `new` constructor for a class without a custom `__init__`.
pub(super) fn default_new(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let taken = one.fields.iter().filter(|field| field.value.is_none());
    let params: Vec<String> = taken.map(|field| format!("{}: {}", field.local, field.ty)).collect();
    let names = one.fields.iter().map(|field| match &field.value {
        Some(made) => format!("{}: {}", field.name, value(made, 0)),
        None => field.with_local(),
    });

    let names: Vec<String> = names.collect();
    let scope = format!("{}.__init__", one.written);
    let upper = one.fields.iter().any(|field| field.value.is_none() && has_upper(&field.local));
    out.in_scope(&scope, |out| {
        if upper {
            out.line(1, "#[allow(non_snake_case)]", origin);
        }
        out.line(1, &format!("pub fn new({}) -> Self {{", params.join(", ")), origin);
        out.line(2, &one.filled("Self", &names), origin);
        out.line(1, "}", origin);
    });
}

/// Writes the constructor that gets the fields of other files, too, also those that these cannot name.
pub(super) fn from_fields(out: &mut Rust, one: &Struct, made: impl Fn(&[String]) -> String) {
    let origin = Some(one.span);
    let args = one.fields.iter().map(|field| format!("{}: {}", field.local, field.ty));
    let fields: Vec<_> = one.fields.iter().map(|field| field.with_local()).collect();

    let names = |ty: &str| ty.split(|c: char| !c.is_alphanumeric() && c != '_').any(is_private);
    if one.fields.iter().any(|field| names(&field.ty)) {
        out.line(1, "#[allow(private_interfaces)]", origin);
    }
    let args = args.collect::<Vec<_>>().join(", ");
    let names = one.fields.iter().map(|field| field.local.as_str());
    out.attribute(1, allow_names(names), origin);
    out.line(1, &format!("pub(crate) fn __from_fields({args}) -> Self {{"), origin);
    out.line(2, &made(&fields), origin);
    out.line(1, "}", origin);
}

/// Whether a name in Rust is one that stays in its file.
fn is_private(name: &str) -> bool {
    name.len() > 1 && name.starts_with('_')
}

/// Whether formatted generic arguments `<A, B>` contain a type parameter starting with lowercase.
pub(super) fn has_lower_type_param(args: &str) -> bool {
    let Some(inner) = args.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return false;
    };
    inner.split(',').any(|param| is_lower_type(param.trim()))
}

/// Writes associated constants and lazy container accessors inside an `impl` block.
pub fn class_consts(out: &mut Rust, owner: &str, consts: &[Const]) {
    for one in consts {
        let (vis, name, ty) = (public(one.public), &one.name, &one.ty);
        let origin = Some(one.span);

        if !one.is_made {
            let given = value(&one.value, 0);
            out.line(1, &format!("{vis}const {name}: {ty} = {given};"), origin);
        } else {
            let scope = format!("{owner}.{}", name.trim_start_matches("r#"));
            let borrow = if one.thread_local { "" } else { "&'static " };
            out.in_scope(&scope, |out| {
                if has_upper(name) {
                    out.line(1, "#[allow(non_snake_case)]", origin);
                }
                out.line(1, &format!("{vis}fn {name}() -> {borrow}{ty} {{"), origin);

                if one.is_forward {
                    out.line(2, &value(&one.value, 0), origin);
                } else if one.thread_local {
                    out.line(2, &local_static(one, "", "VALUE"), origin);
                    out.line(2, &format!("VALUE.with(|value| <{ty}>::clone(value))"), origin);
                } else {
                    out.line(2, &lazy_static(one, "VALUE"), origin);
                    out.line(2, "&VALUE", origin);
                }
                out.line(1, "}", origin);
            });
        }

        out.line(0, "", None);
    }
}

/// Writes the methods of an error, which has other ones beside them.
pub fn error_methods(out: &mut Rust, one: &Struct) {
    if one.consts.is_empty() && one.methods.is_empty() {
        return;
    }

    out.line(0, &format!("\nimpl {} {{", one.name), Some(one.span));
    class_consts(out, &one.written, &one.consts);
    methods(out, &one.methods);
    out.line(0, "}", Some(one.span));
}
