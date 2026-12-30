//! Classes and errors.

use crate::backend::rust::declarations::classes::recursive;
use crate::backend::rust::declarations::file::{lazy_static, local_static};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Const, Struct};
use crate::layout::{has_upper, is_lower_type};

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

    for method in &one.methods {
        out.line(0, "", None);
        match method.anywhere {
            Some(_) => super::handles::passes_on(out, one, method),
            None => function(out, 1, method),
        }
    }
    out.line(0, "}", origin);
}

/// Writes what an object holds, behind the type that everybody who has it shares, if they do.
fn holds(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let lower = is_lower_type(&one.name) || has_lower_type_param(&one.abilities.args);
    if one.is_shared {
        if lower {
            out.line(0, "#[allow(non_camel_case_types)]", origin);
        }
        handle(out, one);
        super::handles::forward(out, one);
    }

    let derive = one
        .can
        .iter()
        .filter(|name| name.as_str() != "PartialEq" || one.links.is_empty() || !one.auto_eq);
    let traits = derive.cloned().collect::<Vec<_>>().join(", ");
    out.line(0, &format!("#[derive({traits})]"), origin);
    if one.fields.iter().any(|field| has_upper(&field.name)) {
        out.line(0, "#[allow(non_snake_case)]", origin);
    }
    if is_lower_type(&one.data) || has_lower_type_param(&one.abilities.args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }

    let holds = &one.abilities.holds;
    let word = if one.public { "pub " } else { "pub(crate) " };
    out.line(0, &format!("{word}struct {}{holds} {{", one.data), origin);
    for field in &one.fields {
        let text = format!("{}{}: {},", public(field.public), field.name, field.ty);
        out.line(1, &text, Some(field.span));
    }
    out.line(0, "}\n", origin);
    if one.is_shared {
        super::handles::data(out, one);
    }
}

/// Writes the type that everybody who has an object holds: a pointer to what is in it.
fn handle(out: &mut Rust, one: &Struct) {
    // One that may differ from itself by its fields says which object it is first.
    let is_same = one.may_differ && one.can.iter().any(|one| one == "PartialEq");
    let traits = one.can.iter().filter(|name| match name.as_str() {
        "PartialEq" => !is_same,
        name => matches!(name, "Clone" | "Eq"),
    });
    let traits = traits.map(String::as_str).collect::<Vec<_>>().join(", ");

    let word = if one.public { "pub " } else { "pub(crate) " };
    let name = &one.name;
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    let holds = &one.abilities.holds;
    let pointer = pointer(one);

    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let text = format!(
        "\
#[derive({traits})]
{word}struct {name}{holds}({pointer});

{allow}impl{generics} std::ops::Deref for {name}{args} {{
    type Target = {pointer};

    fn deref(&self) -> &Self::Target {{
        &self.0
    }}
}}
"
    );
    out.line(0, &text, Some(one.span));
    if is_same {
        same(out, one);
    }
}

/// Lets an object be equal to itself, and to another one by its fields.
fn same(out: &mut Rust, one: &Struct) {
    let Some(place) = one.abilities.place else { return };
    let (name, args) = (&one.name, &one.abilities.args);
    let generics = &one.abilities.compared;
    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let text = format!(
        "\
{allow}impl{generics} PartialEq for {name}{args} {{
    fn eq(&self, other: &Self) -> bool {{
        {place}(&self.0) == {place}(&other.0) || self.0 == other.0
    }}
}}
"
    );
    out.line(0, &text, Some(one.span));
}

/// The pointer in a handle.
pub fn pointer(one: &Struct) -> String {
    let inside = format!("{}{}", one.data, one.abilities.args);
    match one.owns_parts {
        true => format!("crn::own::Shared<{inside}>"),
        false => format!("crn::Shared<{inside}>"),
    }
}

/// An object with these fields.
fn made(one: &Struct, fields: &str) -> String {
    let fields = format!("{{ {fields} }}").replace("{  }", "{}");
    match one.is_shared {
        true => {
            format!("Self::from({} {fields})", one.data)
        }
        false => format!("Self {fields}"),
    }
}

/// Writes `impl Default` when every public field of `one` has a default value.
fn default_impl(out: &mut Rust, one: &Struct) {
    let Some(defaults) = &one.defaults else { return };
    let values: Vec<String> = defaults.iter().map(|one| value(one, 0)).collect();
    let new = if one.ordered_fields { "__from_fields" } else { "new" };
    let body = format!("Self::{new}({})", values.join(", "));
    super::handles::default_for(out, one, &one.data, &body);
    if one.is_shared {
        let body = format!("{}::default().into()", one.data);
        super::handles::default_for(out, one, &one.name, &body);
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
        let fields = names.join(", ");
        let object = format!("Self {{ {fields} }}").replace("{  }", "{}");
        out.line(2, &object, origin);
        out.line(1, "}", origin);
    });
}

/// Writes the constructor that gets the fields of other files, too, also those that these cannot name.
pub(super) fn from_fields(out: &mut Rust, one: &Struct, made: impl Fn(&str) -> String) {
    let origin = Some(one.span);
    let args = one.fields.iter().map(|field| format!("{}: {}", field.local, field.ty));
    let fields: Vec<_> = one.fields.iter().map(|field| field.with_local()).collect();

    let names = |ty: &str| ty.split(|c: char| !c.is_alphanumeric() && c != '_').any(is_private);
    if one.fields.iter().any(|field| names(&field.ty)) {
        out.line(1, "#[allow(private_interfaces)]", origin);
    }
    let args = args.collect::<Vec<_>>().join(", ");
    out.line(1, &format!("pub(crate) fn __from_fields({args}) -> Self {{"), origin);
    out.line(2, &made(&fields.join(", ")), origin);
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
