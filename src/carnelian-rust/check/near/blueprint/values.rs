//! Qualifying expressions, match cases, and types inside a class blueprint.

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::near::blueprint::OWN;
use crate::program::is_public;
use crate::syntax::tree::{
    Case, CaseKind, Each, Expr, ExprKind, FormatPart, Pattern, Rescue, TypeForm, TypeName,
};
use crate::types::builtins::ERRORS;
use crate::types::{short, Type};

/// Qualifies an expression, rewriting free module-level names.
pub fn qualify_expr(
    checker: &Checker,
    expr: &mut Expr,
    locals: &HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut expr.kind {
        ExprKind::Name(name) if !locals.contains(name) => qualify_value_name(checker, name, why),
        ExprKind::Negate(inner) | ExprKind::Not(inner) => {
            qualify_expr(checker, inner, locals, open, why);
        }
        ExprKind::Attribute { of, .. } | ExprKind::IsNone { of, .. } => {
            qualify_expr(checker, of, locals, open, why);
        }

        ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
            qualify_expr(checker, left, locals, open, why);
            qualify_expr(checker, right, locals, open, why);
        }
        ExprKind::Compare { first, rest } => {
            qualify_expr(checker, first, locals, open, why);
            rest.iter_mut().for_each(|(_, v)| qualify_expr(checker, v, locals, open, why));
        }

        ExprKind::Choice { condition, yes, no } => {
            [condition, yes, no]
                .into_iter()
                .for_each(|v| qualify_expr(checker, v, locals, open, why));
        }
        ExprKind::Rescue { value, how } => {
            qualify_expr(checker, value, locals, open, why);
            if let Rescue::Other(error) = how {
                qualify_expr(checker, error, locals, open, why);
            }
        }

        ExprKind::Call { callee, args } => {
            qualify_expr(checker, callee, locals, open, why);
            args.iter_mut()
                .for_each(|arg| qualify_expr(checker, &mut arg.value, locals, open, why));
        }
        ExprKind::Lambda(lambda) => {
            let mut inner = locals.clone();
            inner.extend(lambda.params.iter().map(|one| one.text.clone()));
            qualify_expr(checker, &mut lambda.value, &inner, open, why);
        }
        _ => qualify_expr_items(checker, expr, locals, open, why),
    }
}

/// Qualifies container, slicing, comprehension, and format expressions.
fn qualify_expr_items(
    checker: &Checker,
    expr: &mut Expr,
    locals: &HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut expr.kind {
        ExprKind::Index { of, at } => {
            qualify_expr(checker, of, locals, open, why);
            qualify_expr(checker, at, locals, open, why);
        }
        ExprKind::Slice { of, from, to, step } => {
            qualify_expr(checker, of, locals, open, why);
            from.iter_mut()
                .chain(to)
                .chain(step)
                .for_each(|one| qualify_expr(checker, one, locals, open, why));
        }

        ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            items.iter_mut().for_each(|one| qualify_expr(checker, one, locals, open, why));
        }

        ExprKind::Dict(entries) => entries.iter_mut().for_each(|(k, v)| {
            qualify_expr(checker, k, locals, open, why);
            qualify_expr(checker, v, locals, open, why);
        }),
        ExprKind::Comprehension(one)
        | ExprKind::Generator(one)
        | ExprKind::SetComprehension(one) => {
            let inner = qualify_each(checker, &mut one.each, locals, open, why);
            qualify_expr(checker, &mut one.element, &inner, open, why);
        }

        ExprKind::DictComprehension(one) => {
            let inner = qualify_each(checker, &mut one.each, locals, open, why);
            qualify_expr(checker, &mut one.key, &inner, open, why);
            qualify_expr(checker, &mut one.value, &inner, open, why);
        }
        ExprKind::Format(parts) => parts.iter_mut().for_each(|part| {
            if let FormatPart::Value { value, .. } = part {
                qualify_expr(checker, value, locals, open, why);
            }
        }),
        _ => {}
    }
}

/// Qualifies the source and guards of a comprehension, returning its bound scope.
fn qualify_each(
    checker: &Checker,
    each: &mut Each,
    locals: &HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) -> HashSet<String> {
    qualify_expr(checker, &mut each.source, locals, open, why);
    let mut inner = locals.clone();
    bind_pattern(&each.target, &mut inner);
    each.conditions.iter_mut().for_each(|one| qualify_expr(checker, one, &inner, open, why));
    inner
}

/// Qualifies a `match` case pattern and binds its introduced names.
pub fn qualify_case(
    checker: &Checker,
    case: &mut Case,
    locals: &mut HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut case.kind {
        CaseKind::Name(name) | CaseKind::Rest(Some(name)) => {
            locals.insert(name.text.clone());
        }
        CaseKind::Value(value) => qualify_expr(checker, value, locals, open, why),
        CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
            all.iter_mut().for_each(|one| qualify_case(checker, one, locals, open, why));
        }

        CaseKind::Made { path, parts } => {
            if let Some(first) = path.first_mut() {
                qualify_item_name(checker, &mut first.text, why);
            }
            if let Some(parts) = parts {
                parts
                    .iter_mut()
                    .for_each(|p| qualify_case(checker, &mut p.case, locals, open, why));
            }
        }

        CaseKind::As(inner, name) => {
            qualify_case(checker, inner, locals, open, why);
            locals.insert(name.text.clone());
        }
        _ => {}
    }
}

/// Qualifies a written type, recursing into type arguments and function return types.
pub fn qualify_type(
    checker: &Checker,
    ty: &mut TypeName,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    ty.args.iter_mut().for_each(|arg| qualify_type(checker, arg, open, why));
    if let TypeForm::Function(Some(gives)) = &mut ty.form {
        qualify_type(checker, gives, open, why);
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

/// Qualifies a free value name if it refers to a module-level item.
fn qualify_value_name(checker: &Checker, name: &mut String, why: &mut Option<String>) {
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
        || checker.written_types.contains_key(name.as_str());
    if is_module_item {
        qualify_item_name(checker, name, why);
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
    *name = if full.contains("::") { full } else { format!("{OWN}{full}") };
}

/// Collects bare names bound by an unpacking target.
pub fn bind_target(target: &Expr, locals: &mut HashSet<String>) {
    match &target.kind {
        ExprKind::Name(name) => {
            locals.insert(name.clone());
        }
        ExprKind::Tuple(parts) => parts.iter().for_each(|one| bind_target(one, locals)),
        _ => {}
    }
}

/// Collects names bound by a `for` or comprehension pattern.
pub fn bind_pattern(pattern: &Pattern, locals: &mut HashSet<String>) {
    match pattern {
        Pattern::Name(name) => {
            locals.insert(name.text.clone());
        }
        Pattern::Several(parts) => parts.iter().for_each(|one| bind_pattern(one, locals)),
    }
}
