//! A file, from its first line to its last.

use crate::backend::rust::declarations::classes::family::{member, open};
use crate::backend::rust::declarations::classes::{
    class, cross_shown, enum_fields, error_methods, records, shown,
};
use crate::backend::rust::declarations::detached::paths::deeper;
use crate::backend::rust::declarations::enums::{enumeration, variants_shown};
use crate::backend::rust::declarations::functions::{function, public};
use crate::backend::rust::declarations::open::{abilities, added, contract, shown_impl, traits};
use crate::backend::rust::docs::doc;
use crate::backend::rust::errors::{error, error_set, parse_error};
use crate::backend::rust::helpers;
use crate::backend::rust::text::Rust;
use crate::backend::rust::values::value;
use crate::form::rust::{Const, Expr, Helper, Module, Struct};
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

    let rest = declarations(module);
    traits(&mut out, module, &rest.text);
    out.append(rest);
    out.text = deeper(&out.text, module.depth);

    helpers::write(&mut out, module, name, module.has_foreign_copied(&file.name));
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
        contract(out, one, module.parents.is_some(), module.needs.copies_deeply);
    }

    for one in &module.enums {
        out.line(0, "", None);
        if let Some(union) = &one.union {
            super::unions::write(out, one, union, has_open_text);
        } else {
            enumeration(out, one);

            enum_fields(out, one);
            if module.needs.copies_deeply {
                super::classes::apart::of_enum(out, one);
            }
            abilities(out, &one.abilities, has_open_text && one.is_shown, module.parents.as_ref());
        }
    }

    structures(out, module, has_open_text);
}

/// Writes the distinct types and the text of those used in collections.
fn scalars(out: &mut Rust, module: &Module) {
    let has_open_text = module.helpers.contains(&Helper::Shown);
    for (name, base, is_public) in &module.distinct {
        distinct(out, name, base, *is_public);
        if module.needs.copies_deeply {
            out.line(0, &format!("\nimpl carnelian_std::Apart for {name} {{"), None);
            out.line(1, "const WAITS: bool = false;\n", None);
            let head = "fn apart_in(&self, _: &mut carnelian_std::Copies) -> Self {";
            out.line(1, &format!("{head} self.clone() }}"), None);
            out.line(0, "}", None);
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
        match one.is_error {
            true => {
                error(out, one, module.needs.contexts);
                error_methods(out, one);
            }
            false => class(out, one),
        }

        // What is written for a handle is for the one that knows the class.
        let exact = Struct { name: one.exact.clone(), ..one.clone() };
        if one.is_shown {
            shown(out, &exact, false, module.needs.goes_round, has_open_text);
        }

        cross_shown(out, one);
        records(out, one);
        if module.needs.copies_deeply && !one.is_error {
            super::classes::apart::of_class(out, one);
        }

        let mut asked = one.abilities.clone();
        if one.is_open {
            abilities(out, &asked.only_contracts(&one.exact), false, module.parents.as_ref());
            (asked.contracts, asked.says_equal) = (Vec::new(), false);
        }
        abilities(out, &asked, has_open_text && one.is_shown, module.parents.as_ref());

        open(out, one, module.needs.copies_deeply);
        member(out, one, module.needs.copies_deeply);
    }

    module.added.iter().for_each(|one| added(out, one));
}

/// Writes a value that has a name in the whole file.
fn constant(out: &mut Rust, one: &Const) {
    let (vis, name, ty) = (public(one.public), &one.name, &one.ty);
    if one.is_made {
        let line = if one.thread_local {
            local_static(one, vis, name)
        } else {
            format!("{vis}{}", lazy_static(one, name))
        };
        out.in_scope(name.trim_start_matches("r#"), |out| out.line(0, &line, Some(one.span)));
    } else {
        let given = value(&one.value, 0);
        out.line(0, &format!("{vis}const {name}: {ty} = {given};"), Some(one.span));
    }
}

/// A constant with pointers in it: one for each thread, or one for all of them where Python has it.
pub(super) fn local_static(one: &Const, vis: &str, name: &str) -> String {
    if !one.for_python {
        return thread_static(one, vis, name);
    }
    let (ty, init) = (&one.ty, value(&one.value, 0));
    let constant = "carnelian_std::shared::python::Constant";
    let of_thread = thread_static(one, vis, name);
    format!(
        "#[cfg(feature = \"python\")]
{vis}static {name}: {constant}<{ty}> = {constant}::new(|| {init});
#[cfg(not(feature = \"python\"))]
{of_thread}"
    )
}

/// A pointer constant lives past thread teardown, which can run without Python's GIL.
fn thread_static(one: &Const, vis: &str, name: &str) -> String {
    let ty = &one.ty;
    let init = value(&one.value, 0).replace('\n', "\n        ");
    format!(
        r#"std::thread_local! {{
    {vis}static {name}: std::mem::ManuallyDrop<{ty}> = {{
        {{
            static OWNER: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

            let here = std::thread::current().id();
            if *OWNER.get_or_init(|| here) != here {{
                panic!("this constant belongs to another thread; use a function that makes a fresh value instead");
            }}
        }}
        std::mem::ManuallyDrop::new({init})
    }};
}}"#
    )
}

/// A shared initializer, using the function directly for a call with no arguments.
pub(super) fn lazy_static(one: &Const, name: &str) -> String {
    let init = match &one.value {
        Expr::Call { function, args } if args.is_empty() => function.clone(),
        other => format!("|| {}", value(other, 0)),
    };
    let lock = "std::sync::LazyLock";
    format!("static {name}: {lock}<{}> = {lock}::new({init});", one.ty)
}
