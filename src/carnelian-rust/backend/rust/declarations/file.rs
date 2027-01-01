//! A file, from its first line to its last.

use crate::backend::rust::declarations::classes::family::{member, open};
use crate::backend::rust::declarations::classes::{
    class, cross_shown, debug, enum_fields, error_methods, records, shown,
};
use crate::backend::rust::declarations::consts::constant;
use crate::backend::rust::declarations::detached::paths::local_paths;
use crate::backend::rust::declarations::enums::{enumeration, variants_shown};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::{
    abilities, added, contract, equal_in_place, shown_impl, traits,
};
use crate::backend::rust::docs::doc;
use crate::backend::rust::errors::{error, error_set, parse_error};
use crate::backend::rust::helpers;
use crate::backend::rust::text::Rust;
use crate::form::rust::{Helper, Module, Struct};
use crate::layout::is_lower_type;
use crate::source::SourceFile;

/// The text of a Rust file that comes from `file`.
pub fn print(module: &Module, file: &SourceFile) -> Rust {
    let mut out = Rust::default();
    out.pointers = module.pointers;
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
    let mut rest = declarations(module);
    traits(&mut out, module, &rest.text);
    let start = out.text.len();
    let raw = std::mem::take(&mut rest.verbatim);
    out.append(rest);

    let mut families = std::collections::BTreeSet::new();
    out.text = local_paths(&out.text, module.depth, |at, used| {
        if let Some(one) = crate::types::builtins::families().find(|one| *one == used) {
            families.insert(one);
        }
        at >= start
            && module.shows.contains(&used)
            && !raw.iter().any(|r| r.contains(&(at - start)))
    });

    helpers::write(&mut out, module, name, module.has_foreign_copied(&file.name), families);

    super::library::write(&mut out, &module.library);
    if module.needs.contexts && module.library.contains_key("sqlite") {
        crate::backend::rust::errors::connection(&mut out, "__crn_std::sqlite::SqliteError", None);
    }
    super::detached::write(&mut out, module.detached.as_deref(), file);
    remap_origins(&mut out, module, file);
    out
}

/// Everything that the file itself declares.
fn declarations(module: &Module) -> Rust {
    let mut out = Rust::default();
    out.pointers = module.pointers;

    for (name, ty) in &module.callbacks {
        out.line(0, &format!("\ntype {name} = {ty};"), None);
    }

    types(&mut out, module);
    module.parses.iter().for_each(|other| parse_error(&mut out, other, module.needs.parse_history));
    for one in &module.error_sets {
        out.line(0, "", None);
        error_set(&mut out, one, module);
    }

    for one in &module.functions {
        out.line(0, "", None);
        function(&mut out, 0, one);
    }

    shown_others(&mut out, module);
    out
}

/// Writes `Repr` (and `Shown` when needed) for structs and enums imported from other files.
fn shown_others(out: &mut Rust, module: &Module) {
    let has_open_text = module.helpers.contains(&Helper::Shown);
    for one in &module.shown_structs {
        shown(out, one, true, module.needs.goes_round, has_open_text);
        if has_open_text {
            shown_impl(out, &one.abilities);
        }
    }

    for one in &module.shown_enums {
        variants_shown(out, one);
        if has_open_text {
            shown_impl(out, &one.abilities);
        }
    }
}

/// Resolves traceback frames and maps shifted spans back to own-file or subclass spans.
fn remap_origins(out: &mut Rust, module: &Module, file: &SourceFile) {
    out.resolve_frames(|span| {
        let (source, orig) = module.resolve_span(span, file);
        (source.name.clone(), source.place(orig.start).line)
    });

    if module.copied.is_empty() {
        return;
    }
    for origin in &mut out.origins {
        *origin = origin.map(|span| module.own_span(span, &file.name));
    }
}

/// Writes the scalar wrapper and its ordinary text.
fn distinct(out: &mut Rust, name: &str, base: &str, is_public: bool) {
    let float = matches!(base, "f32" | "f64");
    let copy = if base == "String" { "" } else { ", Copy" };
    let order = if float { "" } else { ", Eq, Ord, Hash" };
    let traits = format!("Clone{copy}, Debug, Default, PartialEq, PartialOrd{order}");
    let allow = if is_lower_type(name) { "\n#[allow(non_camel_case_types)]" } else { "" };
    out.line(0, &format!("\n#[derive({traits})]{allow}"), None);
    let visibility = public(is_public);
    out.line(0, &format!("{visibility}struct {name}(pub {base});"), None);

    out.line(0, &format!("\nimpl std::fmt::Display for {name} {{"), None);
    out.line(1, "fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {", None);
    let value = match base {
        "f32" => "f.write_str(&crn::float_text(f64::from(self.0)))",
        "f64" => "f.write_str(&crn::float_text(self.0))",
        _ => "std::fmt::Display::fmt(&self.0, f)",
    };
    out.line(2, value, None);
    out.line(1, "}", None);
    out.line(0, "}", None);
}

/// Writes the values of the whole file, its enums and its classes.
fn types(out: &mut Rust, module: &Module) {
    for one in &module.consts {
        out.line(0, "", None);
        constant(out, one);
    }

    scalars(out, module);
    let has_open_text = module.helpers.contains(&Helper::Shown);
    for one in &module.contracts {
        out.line(0, "", None);
        contract(out, one, module.parents.is_some(), module.needs.copies_deeply && one.is_copied);
    }

    for one in &module.enums {
        out.line(0, "", None);
        if let Some(union) = &one.union {
            super::unions::write(out, one, union, has_open_text);
            if union.from.is_none() && module.needs.copies_deeply && one.is_copied {
                super::classes::apart::of_enum(out, one);
            }
        } else {
            enumeration(out, one);

            enum_fields(out, one);
            if module.needs.copies_deeply && one.is_copied {
                super::classes::apart::of_enum(out, one);
            }

            let text = has_open_text && one.is_shown;
            abilities(out, &one.abilities, None, text, module.parents.as_ref());
        }
        debug(out, &one.can, ("", one.name.clone()), one.span);
    }

    structures(out, module, has_open_text);
}

/// Writes how a value is copied that has nothing in common with its copies.
fn value_apart(out: &mut Rust, name: &str) {
    out.line(0, &format!("\nimpl carnelian_std::Apart for {name} {{"), None);
    out.line(1, "const WAITS: bool = false;\n", None);

    let head = "fn apart_in(&self, _: &mut carnelian_std::Copies) -> Self {";
    out.line(1, &format!("{head} self.clone() }}"), None);
    out.line(0, "}", None);
}

/// Writes the distinct types and the text of those used in collections.
fn scalars(out: &mut Rust, module: &Module) {
    let has_open_text = module.helpers.contains(&Helper::Shown);
    for (name, base, is_public) in &module.distinct {
        distinct(out, name, base, *is_public);
        if module.needs.copies_deeply {
            value_apart(out, name);
        }
    }

    for name in &module.shown_distinct {
        out.line(0, &format!("\nimpl crn::Repr for {name} {{"), None);
        out.line(1, "fn write(&self, out: &mut String) {", None);
        out.line(2, "crn::Repr::write(&self.0, out);", None);
        out.line(1, "}", None);
        out.line(0, "}", None);

        if has_open_text {
            out.line(0, &format!("impl crn::Shown for {name} {{"), None);
            out.line(1, "fn shown(&self) -> String { self.to_string() }", None);
            out.line(0, "}", None);
        }
    }
}

/// Writes classes and errors.
fn structures(out: &mut Rust, module: &Module, has_open_text: bool) {
    for one in &module.structs {
        out.line(0, "", None);
        doc(out, 0, "///", &one.doc, Some(one.span));

        if one.is_error {
            error(out, one, &module.needs);
            error_methods(out, one);

            if one.error.is_copied && one.is_copied {
                super::classes::apart::of_error(out, one);
            }
        } else {
            class(out, one);
            let (generics, args) = (&one.abilities.generics, &one.abilities.args);
            debug(out, &one.can, (generics, format!("{}{args}", one.data)), one.span);
        }
        answers(out, module, one, has_open_text);
    }

    module.added.iter().for_each(|one| added(out, one));
}

/// Writes what the objects of a class do because somebody asks for it.
fn answers(out: &mut Rust, module: &Module, one: &Struct, has_open_text: bool) {
    // What is written for a handle is for the one that knows the class.
    let exact = Struct { name: one.exact.clone(), ..one.clone() };
    if one.is_shown {
        shown(out, &exact, false, module.needs.goes_round, has_open_text);
    }
    cross_shown(out, one);
    records(out, one);

    let is_copied = module.needs.copies_deeply && one.is_copied;
    if is_copied && !one.is_error {
        super::classes::apart::of_class(out, one);
    }

    let mut asked = one.abilities.clone();
    if asked.equals_in_place {
        // Two handles are equal where their objects are.
        equal_in_place(out, &asked, &one.data);
        asked.says_equal = false;
    }

    if one.is_open {
        abilities(
            out,
            &asked.only_contracts(&one.exact),
            Some(one),
            false,
            module.parents.as_ref(),
        );
        (asked.contracts, asked.says_equal, asked.is_kin) = (Vec::new(), false, true);
    }
    abilities(out, &asked, Some(one), has_open_text && one.is_shown, module.parents.as_ref());

    open(out, one);
    member(out, one, is_copied);
}
