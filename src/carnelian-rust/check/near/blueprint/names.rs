//! Qualifying types, trait bounds, module-level names, and built-in references in blueprints.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::near::blueprint::{BUILTIN, OWN};
use crate::program::is_public;
use crate::syntax::tree::{Expr, ExprKind, Pattern, TypeForm, TypeName};
use crate::types::builtins::{Function, ERRORS};
use crate::types::{short, Size, Type};

/// Qualifies a generic trait bound (leaving built-in bounds like `Ordered` untouched).
pub fn qualify_bound(
    checker: &Checker,
    ty: &mut TypeName,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    if matches!(ty.name.text.as_str(), "Equal" | "Ordered" | "Key" | "Shown") {
        return;
    }
    qualify_type(checker, ty, open, why);
}

/// Qualifies a written type, recursing into type arguments and function return types.
pub fn qualify_type(
    checker: &Checker,
    ty: &mut TypeName,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    ty.args.iter_mut().for_each(|arg| qualify_type(checker, arg, open, why));
    match &mut ty.form {
        TypeForm::Named | TypeForm::Any | TypeForm::Union | TypeForm::LeftOut => {}
        TypeForm::Function(gives) => {
            gives.iter_mut().for_each(|g| qualify_type(checker, g, open, why));
        }
    }

    let name = &ty.name.text;
    let is_builtin = name.is_empty()
        || open.contains(name)
        || Type::named(name).is_some()
        || matches!(name.as_str(), "list" | "dict" | "set" | "tuple" | "Exception" | "Self");
    if !is_builtin && !matches!(ty.form, TypeForm::Function(_) | TypeForm::LeftOut) {
        qualify_item_name(checker, &mut ty.name.text, why);
    }
}

/// Qualifies a free value name: module items get `self::`/import path, builtins get `builtin::`.
pub fn qualify_value_name(checker: &Checker, name: &mut String, why: &mut Option<String>) {
    if name.contains("::") {
        return;
    }
    if checker.taken.contains_key(name.as_str()) {
        why.get_or_insert_with(|| format!("uses `{name}` from a Rust crate"));
        return;
    }

    let is_module_item = checker.near.contains_key(name.as_str())
        || checker.heads.contains_key(name.as_str())
        || checker.consts.contains_key(name.as_str())
        || checker.enums.contains_key(name.as_str())
        || checker.traits.contains_key(name.as_str())
        || checker.written_types.contains_key(name.as_str());
    if is_module_item {
        qualify_item_name(checker, name, why);
        return;
    }

    let is_builtin = Function::named(name).is_some()
        || Size::named(name).is_some()
        || Type::named(name).is_some()
        || matches!(name.as_str(), "list" | "dict" | "set" | "tuple");
    if is_builtin {
        *name = format!("{BUILTIN}{name}");
    }
}

/// Qualifies a known module-level name with `self::` or its imported path, blocking private items.
pub fn qualify_item_name(checker: &Checker, name: &mut String, why: &mut Option<String>) {
    if name.contains("::") || ERRORS.contains(&name.as_str()) || name == "Exception" {
        return;
    }
    if checker.taken.contains_key(name.as_str()) {
        why.get_or_insert_with(|| format!("uses `{name}` from a Rust crate"));
        return;
    }

    let full = checker.full(name);
    if !is_public(short(&full)) {
        why.get_or_insert_with(|| format!("uses `{name}`, which stays in its file"));
        return;
    }

    let is_near = checker.near.contains_key(name.as_str());
    let is_own = checker.heads.contains_key(name.as_str())
        || checker.consts.contains_key(name.as_str())
        || checker.enums.contains_key(name.as_str())
        || checker.traits.contains_key(name.as_str())
        || checker.written_types.contains_key(name.as_str());
    if is_near {
        *name = full;
    } else if is_own {
        *name = format!("{OWN}{name}");
    }
}

/// Records all plain variable names assigned by an unpacking target into `locals`.
pub fn bind_target(target: &Expr, locals: &mut HashSet<String>) {
    match &target.kind {
        ExprKind::Name(name) => {
            locals.insert(name.clone());
        }
        ExprKind::Tuple(parts) => parts.iter().for_each(|one| bind_target(one, locals)),
        _ => {}
    }
}

/// Records all names introduced by a `for` pattern into `locals`.
pub fn bind_pattern(pattern: &Pattern, locals: &mut HashSet<String>) {
    pattern.names().into_iter().for_each(|n| {
        locals.insert(n.text.clone());
    });
}
