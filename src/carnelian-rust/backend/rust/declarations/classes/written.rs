//! Classes and errors.

use crate::backend::rust::declarations::classes::recursive;
use crate::backend::rust::declarations::file::{lazy_static, local_static};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::methods;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Const, Struct};
use crate::lower::{has_upper, is_lower_type};

/// Writes a struct and its `new`.
pub fn class(out: &mut Rust, one: &Struct) {
    let origin = Some(one.span);
    let params: Vec<String> =
        one.fields.iter().map(|field| format!("{}: {}", field.name, field.ty)).collect();

    holds(out, one);

    // How it is made.
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    if has_lower_type_param(&one.abilities.args) {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }
    out.line(0, &format!("impl{generics} {}{args} {{", one.name), origin);
    class_consts(out, &one.written, &one.consts);
    if one.maker.is_none() {
        default_new(out, one);
    }

    if one.ordered_fields {
        let args = params.join(", ");
        let fields: Vec<_> = one.fields.iter().map(|field| field.name.as_str()).collect();
        out.line(1, &format!("pub(crate) fn __from_fields({args}) -> Self {{"), origin);
        out.line(2, &made(one, &fields.join(", ")), origin);
        out.line(1, "}", origin);
    }

    if let Some(maker) = &one.maker {
        function(out, 1, maker);
    }
    for method in &one.methods {
        out.line(0, "", None);
        function(out, 1, method);
    }
    out.line(0, "}", origin);
    default_impl(out, one);
    recursive::impls(out, one);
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
        if one.can.iter().any(|ability| ability == "Debug") {
            super::debug::handle(out, one);
        }
    }

    out.line(0, &format!("#[derive({})]", one.can.join(", ")), origin);
    if one.fields.iter().any(|field| has_upper(&field.name)) {
        out.line(0, "#[allow(non_snake_case)]", origin);
    }
    let joined = one.is_shared && one.name.ends_with('_');
    if joined || lower {
        out.line(0, "#[allow(non_camel_case_types)]", origin);
    }

    let holds = &one.abilities.holds;
    let data = if one.is_shared { "Data" } else { "" };
    out.line(0, &format!("{}struct {}{data}{holds} {{", public(one.public), one.name), origin);
    for field in &one.fields {
        let text = format!("{}{}: {},", public(field.public), field.name, field.ty);
        out.line(1, &text, Some(field.span));
    }
    out.line(0, "}\n", origin);
}

/// Writes the type that everybody who has an object holds: a pointer to what is in it.
fn handle(out: &mut Rust, one: &Struct) {
    let traits = one.can.iter().filter(|one| matches!(one.as_str(), "Clone" | "PartialEq" | "Eq"));
    let traits = traits.map(String::as_str).collect::<Vec<_>>().join(", ");
    let (word, name) = (public(one.public), &one.name);
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    let (holds, inside) = (&one.abilities.holds, format!("std::cell::RefCell<{name}Data{args}>"));

    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };
    let text = format!(
        "\
#[derive({traits})]
{word}struct {name}{holds}(std::rc::Rc<{inside}>);

{allow}impl{generics} std::ops::Deref for {name}{args} {{
    type Target = {inside};

    fn deref(&self) -> &Self::Target {{
        &self.0
    }}
}}
"
    );
    out.line(0, &text, Some(one.span));
}

/// An object with these fields.
pub fn made(one: &Struct, fields: &str) -> String {
    let fields = format!("{{ {fields} }}").replace("{  }", "{}");
    match one.is_shared {
        true => {
            let name = &one.name;
            format!("Self(std::rc::Rc::new(std::cell::RefCell::new({name}Data {fields})))")
        }
        false => format!("Self {fields}"),
    }
}

/// Writes `impl Default` when every public field of `one` has a default value.
fn default_impl(out: &mut Rust, one: &Struct) {
    let Some(defaults) = &one.defaults else { return };
    let values: Vec<String> = defaults.iter().map(|one| value(one, 0)).collect();
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    line(0, &format!("\nimpl Default for {} {{", one.name));
    line(1, "fn default() -> Self {");
    let new = if one.ordered_fields { "__from_fields" } else { "new" };
    line(2, &format!("Self::{new}({})", values.join(", ")));
    line(1, "}");
    line(0, "}");
}

/// Writes the generated `new` constructor for a class without a custom `__init__`.
fn default_new(out: &mut Rust, one: &Struct) {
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
        out.line(2, &made(one, &names.join(", ")), origin);
        out.line(1, "}", origin);
    });
}

/// Whether formatted generic arguments `<A, B>` contain a type parameter starting with lowercase.
fn has_lower_type_param(args: &str) -> bool {
    let Some(inner) = args.strip_prefix('<').and_then(|s| s.strip_suffix('>')) else {
        return false;
    };
    inner.split(',').any(|param| is_lower_type(param.trim()))
}

/// Writes how an object is written as text, which is how the program makes it.
pub fn shown(out: &mut Rust, one: &Struct, is_foreign: bool) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));

    let (generics, args) = (&one.abilities.generics, &one.abilities.args);
    let generics = generics.replace(": Clone", ": Clone + crn::Repr");
    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };
    line(0, &format!("\n{allow}impl{generics} crn::Repr for {}{args} {{", one.name));
    line(1, "fn write(&self, out: &mut String) {");
    if one.abilities.says_repr {
        line(2, "*out += &self.repr();");
        line(1, "}");
        return line(0, "}");
    }

    if is_foreign && args.is_empty() {
        line(2, "self.__crn_repr(out);");
        line(1, "}");
        return line(0, "}");
    }

    line(2, &format!("*out += \"{}(\";", one.written));
    for (at, field) in one.fields.iter().enumerate() {
        let before = if at > 0 { ", " } else { "" };
        line(2, &format!("*out += \"{before}{}=\";", field.written));

        match &field.repr_expr {
            Some(expr) => line(2, &format!("crn::Repr::write(&{}, out);", value(expr, 0))),
            None if is_foreign && !field.public => {
                let borrow = if one.is_shared { "&*" } else { "" };
                let name = &field.written;
                line(2, &format!("crn::Repr::write({borrow}self.__crn_field_{name}(), out);"));
            }

            None if one.is_shared => {
                line(2, &format!("crn::Repr::write(&self.borrow().{}, out);", field.name));
            }
            None => line(2, &format!("crn::Repr::write(&self.{}, out);", field.name)),
        }
    }

    line(2, "*out += \")\";");
    line(1, "}");
    line(0, "}");
}

/// Exposes `Repr` formatting (or private field readers on generic structs) for other files.
pub fn cross_shown(out: &mut Rust, one: &Struct) {
    if !one.is_cross_shown || one.abilities.says_repr {
        return;
    }

    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    let (holds, args) = (&one.abilities.holds, &one.abilities.args);
    if args.is_empty() {
        line(0, &format!("\nimpl {} {{", one.name));
        line(1, "#[doc(hidden)]");
        line(1, "pub fn __crn_repr(&self, out: &mut String) {");
        line(2, "crn::Repr::write(self, out);");
        line(1, "}");
        return line(0, "}");
    }

    let private: Vec<_> = one.fields.iter().filter(|f| !f.public).collect();
    if private.is_empty() {
        return;
    }

    let allow = if has_lower_type_param(args) { "#[allow(non_camel_case_types)]\n" } else { "" };
    line(0, &format!("\n{allow}impl{holds} {}{args} {{", one.name));
    for field in private {
        line(1, "#[doc(hidden)]");
        let reader = format!("pub fn __crn_field_{}(&self)", field.written);

        if one.is_shared {
            line(1, &format!("{reader} -> std::cell::Ref<'_, {}> {{", field.ty));
            line(2, &format!("std::cell::Ref::map(self.0.borrow(), |one| &one.{})", field.name));
        } else {
            line(1, &format!("{reader} -> &{} {{", field.ty));
            line(2, &format!("&self.{}", field.name));
        }
        line(1, "}");
    }
    line(0, "}");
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
                out.line(1, &format!("{vis}fn {name}() -> {borrow}{ty} {{"), origin);

                if one.is_forward {
                    out.line(2, &value(&one.value, 0), origin);
                } else if one.thread_local {
                    out.line(2, &local_static(one, "", "VALUE"), origin);
                    out.line(2, "VALUE.with(|value| (**value).clone())", origin);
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
