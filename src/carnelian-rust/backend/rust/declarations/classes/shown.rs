//! Classes as text.

use crate::backend::rust::declarations::classes::written::has_lower_type_param;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::Struct;
use crate::source::Span;

/// Writes how an object is written as text, which is how the program makes it.
pub fn shown(out: &mut Rust, one: &Struct, is_foreign: bool, goes_round: bool, open_text: bool) {
    let delegate = one.is_shared && !one.abilities.says_repr;
    if delegate {
        let data = Struct { name: one.data.clone(), is_shared: false, ..one.clone() };
        write_repr(out, &data, is_foreign, false, false);
        if open_text && !one.abilities.says_text && one.abilities.generics.is_empty() {
            out.line(0, &format!("\nimpl crn::Shown for {} {{}}", one.data), Some(one.span));
        }
    }

    // A method that takes the object wherever it stands says it for one without a handle, too.
    if one.abilities.says_in_place {
        says_in_place(out, one);
    }

    // `kind!` writes that of the handle for the file of the class.
    if is_foreign || !delegate || one.families.is_empty() {
        write_repr(out, one, is_foreign, goes_round, delegate);
    }
}

/// What an object says that has no handle, such as a field that somebody owns.
fn says_in_place(out: &mut Rust, one: &Struct) {
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(one.span));
    let (generics, args) = (&one.abilities.generics, &one.abilities.args);

    line(0, &format!("\nimpl{generics} crn::Repr for {}{args} {{", one.data));
    line(1, "fn write(&self, out: &mut String) {");
    line(2, "*out += &Self::repr(&carnelian_std::own::Lent::new(self));");
    line(1, "}");
    line(0, "}");
}

/// The handle guards circular references and delegates to its data.
fn write_repr(out: &mut Rust, one: &Struct, is_foreign: bool, goes_round: bool, delegate: bool) {
    let once = match one.owns_parts {
        true => "write_at(crn::own::place(self)",
        false => "write_at(crn::place(self)",
    };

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

    // One in its place has its own fields, and only the file of an error knows those that are private.
    let is_text = one.abilities.says_text || one.error.repr != "to_string";
    if one.is_error && (is_foreign || is_text) {
        line(2, &format!("*out += &self.{}();", one.error.repr));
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
        line(2, &format!("carnelian_std::Once::{once}, \"...\", out, |out| {{"));
    }
    let deep = if is_once { 3 } else { 2 };
    if delegate {
        line(deep, "crn::Repr::write(&*self.borrow(), out);");
    } else {
        fields_shown(out, one, is_foreign, deep);
    }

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
                line(&format!("crn::Repr::write(&self.borrow().{}, out);", field.path));
            }
            None => line(&format!("crn::Repr::write(&self.{}, out);", field.path)),
        }
    }
    line("*out += \")\";");
}

/// Exposes `Repr` formatting (or private field readers on generic structs) for other files.
pub fn cross_shown(out: &mut Rust, one: &Struct) {
    if !one.is_cross_shown || one.abilities.says_repr {
        return;
    }
    if one.is_shared {
        let data = Struct { name: one.data.clone(), is_shared: false, ..one.clone() };
        readers(out, &data);
    }
    readers(out, one);
}

/// A record can be used in another module either as data or behind a handle.
fn readers(out: &mut Rust, one: &Struct) {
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
            line(2, &format!("std::cell::Ref::map(self.0.borrow(), |one| &one.{})", field.path));
        } else {
            line(1, &format!("{reader} -> &{} {{", field.ty));
            line(2, &format!("&self.{}", field.path));
        }
        line(1, "}");
    }
    line(0, "}");
}

/// Writes the `Debug` that Rust does not derive for something with a function in it, which is no more than its name.
pub fn debug(out: &mut Rust, can: &[String], (generics, name): (&str, String), span: Span) {
    if can.iter().any(|one| one == "Debug") {
        return;
    }
    let mut line = |deep: usize, text: &str| out.line(deep, text, Some(span));
    let short = name.split('<').next().unwrap_or_default();
    line(0, "");
    line(0, &format!("impl{generics} std::fmt::Debug for {name} {{"));
    line(1, "fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {");
    line(2, &format!("out.write_str({short:?})"));
    line(1, "}");
    line(0, "}");
}
