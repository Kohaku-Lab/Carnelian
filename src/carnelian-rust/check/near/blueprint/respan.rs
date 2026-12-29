//! Remapping spans inside a foreign class blueprint to a valid span in the inheriting file.

use crate::source::Span;
use crate::syntax::tree::{
    Case, CaseKind, Class, Each, Expr, ExprKind, FormatPart, Function, Name, Param, Pattern,
    Rescue, Stmt, StmtKind, TypeForm, TypeName,
};

/// Sets every span in a copied foreign class to `span`.
pub fn respan_class(class: &mut Class, span: Span) {
    class.name.span = span;
    class.exported.iter_mut().for_each(|n| n.span = span);
    class.derives.iter_mut().for_each(|n| n.span = span);
    class.bases.iter_mut().chain(&mut class.added).for_each(|ty| respan_type(ty, span));

    for field in &mut class.fields {
        respan_param(field, span);
    }
    for method in &mut class.methods {
        respan_function(method, span);
    }
    if let Some(maker) = &mut class.maker {
        respan_function(maker, span);
    }
}

/// Sets every span in a type name.
fn respan_type(ty: &mut TypeName, span: Span) {
    ty.name.span = span;
    ty.args.iter_mut().for_each(|arg| respan_type(arg, span));
    if let TypeForm::Function(Some(gives)) = &mut ty.form {
        respan_type(gives, span);
    }
}

/// Sets every span in a parameter or field.
fn respan_param(param: &mut Param, span: Span) {
    param.name.span = span;
    respan_type(&mut param.ty, span);
    param.default.iter_mut().for_each(|one| respan_expr(one, span));
}

/// Sets every span in a method or inner function.
fn respan_function(func: &mut Function, span: Span) {
    func.name.span = span;
    func.exported.iter_mut().for_each(|n| n.span = span);
    func.receiver.iter_mut().for_each(|r| r.span = span);
    func.contract.iter_mut().for_each(|c| respan_type(c, span));

    for generic in &mut func.generics {
        generic.name.span = span;
        generic.bounds.iter_mut().for_each(|t| respan_type(t, span));
    }
    func.params.iter_mut().for_each(|p| respan_param(p, span));

    func.gives.iter_mut().for_each(|g| respan_type(g, span));
    func.raises.iter_mut().for_each(|e| e.span = span);
    func.body.iter_mut().for_each(|line| respan_stmt(line, span));
}

/// Sets every span in a statement.
fn respan_stmt(line: &mut Stmt, span: Span) {
    line.span = span;
    match &mut line.kind {
        StmtKind::Return(value) => value.iter_mut().for_each(|one| respan_expr(one, span)),
        StmtKind::Raise { error, cause } => {
            respan_expr(error, span);
            cause.iter_mut().for_each(|one| respan_expr(one, span));
        }

        StmtKind::Assign { name, ty, value } => {
            name.span = span;
            ty.iter_mut().for_each(|ty| respan_type(ty, span));
            respan_expr(value, span);
        }
        StmtKind::Put { place, value }
        | StmtKind::Update { place, value, .. }
        | StmtKind::Unpack { target: place, rest: _, value } => {
            respan_expr(place, span);
            respan_expr(value, span);
        }

        StmtKind::Delete(value) | StmtKind::Value(value) => respan_expr(value, span),
        StmtKind::Assert { condition, message } => {
            respan_expr(condition, span);
            message.iter_mut().for_each(|one| respan_expr(one, span));
        }
        StmtKind::Rust(lines) => lines.iter_mut().for_each(|one| one.span = span),
        _ => respan_flow(line, span),
    }
}

/// Sets every span in control-flow statements and inner functions.
fn respan_flow(line: &mut Stmt, span: Span) {
    match &mut line.kind {
        StmtKind::If { branches, otherwise } => {
            for (cond, body) in branches {
                respan_expr(cond, span);
                body.iter_mut().for_each(|one| respan_stmt(one, span));
            }
            otherwise.iter_mut().for_each(|one| respan_stmt(one, span));
        }
        StmtKind::While { condition, body } => {
            respan_expr(condition, span);
            body.iter_mut().for_each(|one| respan_stmt(one, span));
        }

        StmtKind::For { target, source, body } => {
            respan_pattern(target, span);
            respan_expr(source, span);
            body.iter_mut().for_each(|one| respan_stmt(one, span));
        }
        StmtKind::With { items, body } => {
            for item in items {
                respan_expr(&mut item.value, span);
                item.name.iter_mut().for_each(|n| n.span = span);
            }
            body.iter_mut().for_each(|one| respan_stmt(one, span));
        }

        StmtKind::Try { body, handlers, otherwise, finally } => {
            body.iter_mut().for_each(|one| respan_stmt(one, span));
            for handler in handlers {
                handler.errors.iter_mut().for_each(|e| e.span = span);
                handler.name.iter_mut().for_each(|n| n.span = span);
                handler.body.iter_mut().for_each(|one| respan_stmt(one, span));
            }
            otherwise.iter_mut().for_each(|one| respan_stmt(one, span));
            finally.iter_mut().for_each(|one| respan_stmt(one, span));
        }

        StmtKind::Match { subject, arms, .. } => {
            respan_expr(subject, span);
            for arm in arms {
                respan_case(&mut arm.case, span);
                arm.guard.iter_mut().for_each(|one| respan_expr(one, span));
                arm.body.iter_mut().for_each(|one| respan_stmt(one, span));
            }
        }
        StmtKind::Function(inner) => respan_function(inner, span),
        _ => {}
    }
}

/// Sets every span in an expression.
fn respan_expr(expr: &mut Expr, span: Span) {
    expr.span = span;
    match &mut expr.kind {
        ExprKind::Negate(inner) | ExprKind::Not(inner) | ExprKind::IsNone { of: inner, .. } => {
            respan_expr(inner, span);
        }
        ExprKind::Attribute { of, name } => {
            respan_expr(of, span);
            name.span = span;
        }

        ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
            respan_expr(left, span);
            respan_expr(right, span);
        }

        ExprKind::Compare { first, rest } => {
            respan_expr(first, span);
            rest.iter_mut().for_each(|(_, v)| respan_expr(v, span));
        }
        ExprKind::Choice { condition, yes, no } => {
            [condition, yes, no].into_iter().for_each(|one| respan_expr(one, span));
        }

        ExprKind::Rescue { value, how } => {
            respan_expr(value, span);
            if let Rescue::Other(error) = how {
                respan_expr(error, span);
            }
        }

        ExprKind::Call { callee, args } => {
            respan_expr(callee, span);
            for arg in args {
                arg.name.iter_mut().for_each(|n| n.span = span);
                respan_expr(&mut arg.value, span);
            }
        }

        ExprKind::Lambda(lambda) => {
            lambda.params.iter_mut().for_each(|p| p.span = span);
            respan_expr(&mut lambda.value, span);
        }
        ExprKind::Index { of, at } => {
            respan_expr(of, span);
            respan_expr(at, span);
        }
        _ => respan_collection(expr, span),
    }
}

/// Sets every span in collection, comprehension, and format expressions.
fn respan_collection(expr: &mut Expr, span: Span) {
    match &mut expr.kind {
        ExprKind::Slice { of, from, to, step } => {
            respan_expr(of, span);
            from.iter_mut().chain(to).chain(step).for_each(|one| respan_expr(one, span));
        }
        ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            items.iter_mut().for_each(|one| respan_expr(one, span));
        }

        ExprKind::Dict(entries) => entries.iter_mut().for_each(|(k, v)| {
            respan_expr(k, span);
            respan_expr(v, span);
        }),
        ExprKind::Comprehension(one)
        | ExprKind::Generator(one)
        | ExprKind::SetComprehension(one) => {
            respan_each(&mut one.each, span);
            respan_expr(&mut one.element, span);
        }

        ExprKind::DictComprehension(one) => {
            respan_each(&mut one.each, span);
            respan_expr(&mut one.key, span);
            respan_expr(&mut one.value, span);
        }
        ExprKind::Format(parts) => parts.iter_mut().for_each(|part| {
            if let FormatPart::Value { value, .. } = part {
                respan_expr(value, span);
            }
        }),
        _ => {}
    }
}

/// Sets every span in a comprehension header.
fn respan_each(each: &mut Each, span: Span) {
    respan_pattern(&mut each.target, span);
    respan_expr(&mut each.source, span);
    each.conditions.iter_mut().for_each(|one| respan_expr(one, span));
}

/// Sets every span in a `for` pattern.
fn respan_pattern(pattern: &mut Pattern, span: Span) {
    match pattern {
        Pattern::Name(Name { span: at, .. }) => *at = span,
        Pattern::Several(parts) => parts.iter_mut().for_each(|one| respan_pattern(one, span)),
    }
}

/// Sets every span in a `match` case pattern.
fn respan_case(case: &mut Case, span: Span) {
    case.span = span;
    match &mut case.kind {
        CaseKind::Name(name) | CaseKind::Rest(Some(name)) => name.span = span,
        CaseKind::Value(value) => respan_expr(value, span),
        CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
            all.iter_mut().for_each(|one| respan_case(one, span));
        }

        CaseKind::Made { path, parts } => {
            path.iter_mut().for_each(|n| n.span = span);
            if let Some(parts) = parts {
                for part in parts {
                    part.name.iter_mut().for_each(|n| n.span = span);
                    respan_case(&mut part.case, span);
                }
            }
        }

        CaseKind::As(inner, name) => {
            respan_case(inner, span);
            name.span = span;
        }
        _ => {}
    }
}
