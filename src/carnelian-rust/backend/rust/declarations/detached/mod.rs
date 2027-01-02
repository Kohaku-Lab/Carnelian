//! The functions that Python calls without its GIL, in a private module of their own.
//!
//! - `inside`: copies of the functions that meet containers, with pointers of one thread
//! - around it: a function for each one that Python may call, which takes data and gives data

mod data;
pub(super) mod paths;
#[cfg(test)]
mod tests;

use crate::backend::rust::declarations::detached::data::{given, gone};
use crate::backend::rust::declarations::detached::paths::deeper;
use crate::backend::rust::declarations::print;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Detached, Entry, EntryParam, Failure};
use crate::layout;
use crate::layout::allow_names;
use crate::program::{containers, is_container, Mode};
use crate::source::SourceFile;
use crate::types::Type;

/// Writes the module, which is there only where Python is.
pub fn write(out: &mut Rust, one: Option<&Detached>, file: &SourceFile) {
    let Some(one) = one else { return };
    let above = "super";

    out.line(0, "\n/// What runs while others of Python run, too.", None);
    out.line(0, "#[cfg(feature = \"python\")]", None);
    out.line(0, "mod detached {", None);
    out.line(1, "#[allow(unused_imports)]", None);
    out.line(1, &format!("use {above}::*;"), None);
    one.entries.iter().for_each(|item| entry(out, item, one.module.needs.parse_history));

    if !one.module.functions.is_empty() {
        out.line(1, "\n#[allow(dead_code, unused_imports)]", None);
        out.line(1, "mod inside {", None);
        out.line(2, &format!("use {above}::{above}::*;"), None);
        let rust = print(&one.module, file);
        out.line(0, rust.text.trim_end_matches('\n'), None);
        out.line(1, "}", None);
    }
    out.line(0, "}", None);
}

/// Writes a function that Python calls.
fn entry(out: &mut Rust, one: &Entry, history: bool) {
    let origin = Some(one.span);
    let (seen, made) = (free(one, "seen"), free(one, "made"));

    let params: Vec<String> = one.params.iter().map(taken).collect();
    let names = one.params.iter().map(|param| param.name.as_str()).chain([one.name.as_str()]);
    let allow = allow_names(names);
    let head = format!("\n{allow}pub fn {}({}){} {{", one.name, params.join(", "), result(one));
    let head = deeper(&head, 1);
    out.line(1, &head, origin);
    arguments(one, &seen).iter().for_each(|line| out.line(2, line, origin));

    // The call, with an error that the file knows.
    let from = if one.is_copied { "inside" } else { "super" };
    let args: Vec<String> = one.params.iter().map(passed).collect();
    out.line(2, &format!("let {made} = {from}::{}({});", one.name, args.join(", ")), origin);
    let failure = one.fails.as_ref().filter(|_| one.is_copied);
    if let Some(way) = failure.and_then(|one| failed(one, history)) {
        out.line(2, &format!("let {made} = {made}.map_err(|error| {way});"), origin);
    }

    // What it gives.
    if containers(&one.gives) > 0 {
        let data = |from: &str| gone(&one.gives, from, &seen, one.gives_own);
        let value = match one.fails {
            Some(_) => format!("{made}.map(|one| {})", data("one")),
            None => data(&made),
        };
        out.line(2, &format!("let {made} = {value};"), origin);
    }
    let last = if one.tells { format!("({made}, {seen}.again())") } else { made };
    out.line(2, &last, origin);
    out.line(1, "}", origin);
}

/// The lines that take the containers of the arguments into objects.
fn arguments(one: &Entry, seen: &str) -> Vec<String> {
    let has_some = |ty: &Type| containers(ty) > 0;
    let crossing = "carnelian_std::shared::crossing";
    let mut lines = Vec::new();
    if has_some(&one.gives) || one.params.iter().any(|arg| has_some(&arg.ty)) {
        lines.push(format!("let mut {seen} = {crossing}::Seen::new({});", one.tells));
    }

    for arg in one.params.iter().filter(|arg| has_some(&arg.ty)) {
        let name = &arg.name;
        let value = match arg.mode {
            Mode::Mutable => format!("{crossing}::Changed::new({name}, &mut {seen})"),
            Mode::Take => format!("{seen}.alone({name}, |one, _| one)"),
            Mode::Read => given(&arg.ty, name, seen),
        };
        lines.push(format!("let {name} = {value};"));
    }
    lines
}

/// A name that no parameter has.
fn free(one: &Entry, name: &str) -> String {
    let mut name = name.to_owned();
    while one.params.iter().any(|arg| arg.name == name) {
        name.push('_');
    }
    name
}

/// A parameter with the type of its data.
fn taken(one: &EntryParam) -> String {
    let lent = if one.mode == Mode::Mutable { "&mut " } else { "" };
    format!("{}: {lent}{}", one.name, layout::data(&one.ty))
}

/// What the function in the program gets for a parameter.
fn passed(one: &EntryParam) -> String {
    let name = &one.name;
    match (one.mode, one.is_view && is_container(&one.ty)) {
        (Mode::Mutable, true) => format!("&mut {name}.now().borrow_mut()"),
        (Mode::Mutable, false) => format!("{name}.now()"),
        (Mode::Read, true) => format!("&{name}.borrow()"),
        _ if one.is_lent => format!("&{name}"),
        _ => name.clone(),
    }
}

/// The type of all that comes back.
fn result(one: &Entry) -> String {
    let data = layout::data(&one.gives);
    let data = match &one.fails {
        Some(failure) => format!("Result<{data}, {}>", failure.ty),
        None => data,
    };
    match (one.tells, one.fails.is_none() && one.gives == Type::None) {
        (true, _) => format!(" -> ({data}, Vec<(usize, usize)>)"),
        (_, true) => String::new(),
        _ => format!(" -> {data}"),
    }
}

/// An error of the copy as that of the file, unless it is the same type.
fn failed(one: &Failure, history: bool) -> Option<String> {
    let same = |error: &str, value: &str| match error {
        "ParseError" => {
            crate::form::rust::Module::parse_error("super::crn::ParseError", value, history)
        }
        _ => value.to_owned(),
    };
    if let [(error, _)] = one.cases.as_slice() {
        return (error == "ParseError").then(|| same(error, "error"));
    }

    let ty = &one.ty;
    let case = |(error, case): &(String, String)| {
        format!("inside::{ty}::{case}(error) => super::{ty}::{case}({}), ", same(error, "error"))
    };
    Some(format!("match error {{ {}}}", one.cases.iter().map(case).collect::<String>()))
}
