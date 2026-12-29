//! Exhaustive mutable traversal of expressions, comprehension clauses, and match cases.
//!
//! Lists every variant and field explicitly (no `_ =>` and no `..`).

use crate::syntax::tree::walk::mutate::VisitMut;
use crate::syntax::tree::{
    Arg, Case, CaseKind, Each, Expr, ExprKind, FormatPart, Lambda, Pattern, Rescue,
};

/// Walks an expression mutably. Lists every `ExprKind` variant and field explicitly.
pub fn visit_expr(expr: &mut Expr, visit: &mut impl VisitMut) {
    visit.expr(expr);
    match &mut expr.kind {
        ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Text(_) | ExprKind::Bytes(_) => {}
        ExprKind::Bool(_) | ExprKind::None | ExprKind::Name(_) => {}

        ExprKind::Bind { name, value } => visit_named(name, value, visit),
        ExprKind::Unpacked { dict: _, value } => visit_expr(value, visit),
        ExprKind::Negate(one) | ExprKind::Not(one) | ExprKind::IsNone { of: one, is_not: _ } => {
            visit_expr(one, visit);
        }
        ExprKind::Attribute { of, name } => visit_named(name, of, visit),
        ExprKind::Binary { op: _, left, right }
        | ExprKind::Logic { op: _, left, right }
        | ExprKind::Index { of: left, at: right } => visit_pair(left, right, visit),

        ExprKind::Compare { first, rest } => visit_compare(first, rest, visit),
        ExprKind::Choice { condition, yes, no } => {
            visit_many([&mut **condition, &mut **yes, &mut **no], visit);
        }
        ExprKind::Rescue { value, how } => visit_rescue(value, how, visit),
        ExprKind::Call { callee, args } => visit_call(callee, args, visit),
        ExprKind::Lambda(lambda) => visit_lambda(lambda, visit),

        ExprKind::Slice { of, from, to, step } => visit_slice(of, [from, to, step], visit),
        ExprKind::List(all) | ExprKind::Tuple(all) | ExprKind::Set(all) => visit_many(all, visit),
        ExprKind::Expanded { dict: _, parts } => {
            parts.iter_mut().for_each(|(_, part)| visit_expr(part, visit));
        }
        ExprKind::Dict(all) => all.iter_mut().for_each(|(k, v)| visit_pair(k, v, visit)),

        ExprKind::Comprehension(one)
        | ExprKind::Generator(one)
        | ExprKind::SetComprehension(one) => visit_comp(one, visit),
        ExprKind::DictComprehension(one) => visit_dict_comp(one, visit),
        ExprKind::Format(parts) => visit_format(parts, visit),
    }
    visit.leave_expr(expr);
}

/// Walks an expression paired with a name token (attribute or bind).
fn visit_named(name: &mut crate::syntax::tree::Name, expr: &mut Expr, visit: &mut impl VisitMut) {
    visit_expr(expr, visit);
    visit.name(name);
}

/// Walks a chained comparison mutably.
fn visit_compare(
    first: &mut Expr,
    rest: &mut [(crate::syntax::tree::Comparison, Expr)],
    visit: &mut impl VisitMut,
) {
    visit_expr(first, visit);
    rest.iter_mut().for_each(|(_, v)| visit_expr(v, visit));
}

/// Walks a list, set, or generator comprehension mutably.
fn visit_comp(one: &mut crate::syntax::tree::Comprehension, visit: &mut impl VisitMut) {
    visit_each(&mut one.each, visit);
    visit_expr(&mut one.element, visit);
}

/// Walks a dict comprehension mutably.
fn visit_dict_comp(one: &mut crate::syntax::tree::DictComprehension, visit: &mut impl VisitMut) {
    visit_each(&mut one.each, visit);
    visit_pair(&mut one.key, &mut one.value, visit);
}

/// Walks two expressions mutably.
fn visit_pair(left: &mut Expr, right: &mut Expr, visit: &mut impl VisitMut) {
    visit_expr(left, visit);
    visit_expr(right, visit);
}

/// Walks a list of expressions mutably.
fn visit_many<'a>(all: impl IntoIterator<Item = &'a mut Expr>, visit: &mut impl VisitMut) {
    all.into_iter().for_each(|one| visit_expr(one, visit));
}

/// Walks a rescue expression (`value or raise error`).
fn visit_rescue(value: &mut Expr, how: &mut Rescue, visit: &mut impl VisitMut) {
    visit_expr(value, visit);
    match how {
        Rescue::Pass | Rescue::Stop => {}
        Rescue::Other(error) => visit_expr(error, visit),
    }
}

/// Walks a call expression and its arguments mutably.
fn visit_call(callee: &mut Expr, args: &mut [Arg], visit: &mut impl VisitMut) {
    visit_expr(callee, visit);
    for arg in args {
        arg.name.iter_mut().for_each(|n| visit.name(n));
        visit_expr(&mut arg.value, visit);
    }
}

/// Walks a lambda expression mutably.
fn visit_lambda(lambda: &mut Lambda, visit: &mut impl VisitMut) {
    lambda.params.iter_mut().for_each(|p| visit.name(p));
    visit_expr(&mut lambda.value, visit);
}

/// Walks a slice expression mutably.
fn visit_slice(of: &mut Expr, ends: [&mut Option<Box<Expr>>; 3], visit: &mut impl VisitMut) {
    visit_expr(of, visit);
    ends.into_iter().flatten().for_each(|one| visit_expr(one, visit));
}

/// Walks format string parts mutably.
fn visit_format(parts: &mut [FormatPart], visit: &mut impl VisitMut) {
    for part in parts {
        match part {
            FormatPart::Text(_) => {}
            FormatPart::Value { value, debug: _, repr: _, spec: _ } => visit_expr(value, visit),
        }
    }
}

/// Walks a comprehension header chain (`for ... in ... if ...`) mutably.
fn visit_each(each: &mut Each, visit: &mut impl VisitMut) {
    visit.each(each);
    visit_pattern(&mut each.target, visit);
    visit_expr(&mut each.source, visit);
    each.conditions.iter_mut().for_each(|one| visit_expr(one, visit));
    each.next.iter_mut().for_each(|next| visit_each(next, visit));
}

/// Walks a `for` target pattern mutably.
pub fn visit_pattern(pattern: &mut Pattern, visit: &mut impl VisitMut) {
    match pattern {
        Pattern::Name(name) => visit.name(name),
        Pattern::Several(parts) => parts.iter_mut().for_each(|one| visit_pattern(one, visit)),
    }
}

/// Walks a `match` case pattern mutably.
pub fn visit_case(case: &mut Case, visit: &mut impl VisitMut) {
    visit.case(case);
    match &mut case.kind {
        CaseKind::Any => {}
        CaseKind::Name(name) => visit.name(name),
        CaseKind::Rest(name) => name.iter_mut().for_each(|n| visit.name(n)),
        CaseKind::Value(value) => visit_expr(value, visit),

        CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
            all.iter_mut().for_each(|one| visit_case(one, visit));
        }

        CaseKind::Made { path, parts } => {
            path.iter_mut().for_each(|n| visit.name(n));
            if let Some(parts) = parts {
                for part in parts {
                    part.name.iter_mut().for_each(|n| visit.name(n));
                    visit_case(&mut part.case, visit);
                }
            }
        }

        CaseKind::As(inner, name) => {
            visit_case(inner, visit);
            visit.name(name);
        }
    }
}
