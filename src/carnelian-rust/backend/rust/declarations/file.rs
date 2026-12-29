//! A file, from its first line to its last.

use crate::backend::rust::declarations::classes::{class, error_methods, shown};
use crate::backend::rust::declarations::enums::{enumeration, variants_shown};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::{abilities, added, contract, kinds};
use crate::backend::rust::docs::doc;
use crate::backend::rust::errors::{error, error_set, parse_error};
use crate::backend::rust::helpers;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::lower::forms::{Const, Helper, Module};
use crate::source::SourceFile;

/// The text of a Rust file that comes from `file`.
pub fn print(module: &Module, file: &SourceFile) -> Rust {
    let mut out = Rust::default();

    let name = (!module.stands_alone).then_some(file.name.as_str());

    // What the file is, and what it shows.
    if let Some(name) = name {
        let head = format!("// Made by Carnelian from {name}. Change that file, not this one.");
        out.line(0, &head, None);
    }

    if module.doc.is_some() {
        if name.is_some() {
            out.line(0, "", None);
        }
        doc(&mut out, 0, "//!", &module.doc, None);
    }

    for shown in &module.shows {
        out.line(0, &format!("\npub use crn::{shown};"), None);
    }

    if !module.uses.is_empty() {
        out.line(0, "", None);
        module.uses.iter().for_each(|one| out.line(0, &format!("use {one} as _;"), None));
    }
    types(&mut out, module);
    module.parses.iter().for_each(|other| parse_error(&mut out, other));
    for one in &module.error_sets {
        out.line(0, "", None);
        error_set(&mut out, one);
    }

    for one in &module.functions {
        out.line(0, "", None);
        function(&mut out, 0, one);
    }

    module.shown_structs.iter().for_each(|one| shown(&mut out, one));
    module.shown_enums.iter().for_each(|one| variants_shown(&mut out, one));

    let has_tests = module.functions.iter().any(|one| one.is_test);
    helpers::write(&mut out, &module.helpers, name, has_tests);
    super::library::write(&mut out, &module.library);
    out
}

/// Writes the values of the whole file, its enums and its classes.
fn types(out: &mut Rust, module: &Module) {
    for one in &module.consts {
        out.line(0, "", None);
        constant(out, one);
    }

    let has_open_text = module.helpers.contains(&Helper::Shown);
    for one in &module.contracts {
        out.line(0, "", None);
        contract(out, one);
    }
    for one in &module.enums {
        out.line(0, "", None);
        enumeration(out, one);
        abilities(out, &one.abilities, has_open_text && one.is_shown);
    }

    for one in &module.structs {
        out.line(0, "", None);
        doc(out, 0, "///", &one.doc, Some(one.span));
        match one.is_error {
            true => {
                error(out, one);
                error_methods(out, one);
            }
            false => class(out, one),
        }

        if one.is_shown {
            shown(out, one);
        }
        abilities(out, &one.abilities, has_open_text && one.is_shown);
    }
    module.kinds.iter().for_each(|one| kinds(out, one));
    module.added.iter().for_each(|one| added(out, one));
}

/// Writes a value that has a name in the whole file.
fn constant(out: &mut Rust, one: &Const) {
    let (public, name, ty) = (public(one.public), &one.name, &one.ty);
    let given = value(&one.value, 0);

    let line = match one.is_made {
        false => format!("{public}const {name}: {ty} = {given};"),
        true => {
            let lock = "std::sync::LazyLock";
            format!("{public}static {name}: {lock}<{ty}> = {lock}::new(|| {given});")
        }
    };
    out.line(0, &line, Some(one.span));
}
