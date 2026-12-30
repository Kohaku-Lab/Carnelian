//! Classes as text.

use crate::backend::rust::declarations::classes::written::has_lower_type_param;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Pointers, Struct};

/// Writes how an object is written as text, which is how the program makes it.
pub fn shown(out: &mut Rust, one: &Struct, is_foreign: bool, goes_round: bool) {
    let is_spelled = out.pointers == Pointers::Spelled;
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

    // It may be in itself, however far inside.
    let is_once = goes_round && one.is_shared;
    if is_once {
        line(
            2,
            match (is_spelled, one.owns_parts) {
                (true, _) => "carnelian_std::Once::write(&**self, \"...\", out, |out| {",
                (_, true) => {
                    "carnelian_std::Once::write_at(crn::own::place(self), \"...\", out, |out| {"
                }
                _ => "carnelian_std::Once::write_at(crn::place(self), \"...\", out, |out| {",
            },
        );
    }
    fields_shown(out, one, is_foreign, if is_once { 3 } else { 2 });

    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    if is_once {
        line(2, "});");
    }
    line(1, "}");
    line(0, "}");
}

/// Writes the name of a class with its fields.
fn fields_shown(out: &mut Rust, one: &Struct, is_foreign: bool, deep: usize) {
    let mut line = |text: &str| out.line(deep, text, Some(one.span));
    line(&format!("*out += \"{}(\";", one.written));

    for (at, field) in one.fields.iter().enumerate() {
        let before = if at > 0 { ", " } else { "" };
        line(&format!("*out += \"{before}{}=\";", field.written));

        match &field.repr_expr {
            Some(expr) => line(&format!("crn::Repr::write(&{}, out);", value(expr, 0))),
            None if is_foreign && !field.public => {
                let borrow = if one.is_shared { "&*" } else { "" };
                let name = &field.written;
                line(&format!("crn::Repr::write({borrow}self.__crn_field_{name}(), out);"));
            }

            None if one.is_shared => {
                line(&format!("crn::Repr::write(&self.borrow().{}, out);", field.name));
            }
            None => line(&format!("crn::Repr::write(&self.{}, out);", field.name)),
        }
    }
    line("*out += \")\";");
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
