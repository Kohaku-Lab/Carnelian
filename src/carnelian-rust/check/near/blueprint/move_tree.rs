//! Moving qualified references inside a class blueprint when imported into another file.

use crate::check::near::blueprint::{Blueprint, OWN};
use crate::check::near::moving::moved;
use crate::syntax::tree::{
    Case, CaseKind, Each, Expr, ExprKind, FormatPart, Function, Rescue, Stmt, StmtKind, TypeForm,
    TypeName,
};

/// Moves every qualified reference inside a blueprint as another file sees it via `path`.
pub fn moved_blueprint(path: &str, one: &Blueprint) -> Blueprint {
    let mut class = one.class.clone();
    class.name.text = move_ref(path, &class.name.text);

    for base in class.bases.iter_mut().chain(&mut class.added) {
        move_type(path, base);
    }
    for field in &mut class.fields {
        move_type(path, &mut field.ty);
        if let Some(default) = &mut field.default {
            move_expr(path, default);
        }
    }
    for method in &mut class.methods {
        move_function(path, method);
    }

    Blueprint {
        class,
        blocked: one.blocked.clone(),
        blocked_defaults: one.blocked_defaults.clone(),
    }
}

/// Moves one qualified reference via `path`, leaving local and builtin names untouched.
fn move_ref(path: &str, name: &str) -> String {
    match name.strip_prefix(OWN) {
        Some(own) => moved(path, own),
        None if name.contains("::") => moved(path, name),
        None => name.to_owned(),
    }
}

/// Moves qualified names inside a written type.
fn move_type(path: &str, ty: &mut TypeName) {
    ty.name.text = move_ref(path, &ty.name.text);
    ty.args.iter_mut().for_each(|arg| move_type(path, arg));
    if let TypeForm::Function(Some(gives)) = &mut ty.form {
        move_type(path, gives);
    }
}

/// Moves qualified names inside a method or inner function.
fn move_function(path: &str, func: &mut Function) {
    if let Some(contract) = &mut func.contract {
        move_type(path, contract);
    }

    for param in &mut func.params {
        move_type(path, &mut param.ty);
        if let Some(default) = &mut param.default {
            move_expr(path, default);
        }
    }

    if let Some(gives) = &mut func.gives {
        move_type(path, gives);
    }
    func.raises.iter_mut().for_each(|e| e.text = move_ref(path, &e.text));
    func.body.iter_mut().for_each(|line| move_stmt(path, line));
}

/// Moves qualified names inside a statement.
fn move_stmt(path: &str, line: &mut Stmt) {
    match &mut line.kind {
        StmtKind::Return(value) => value.iter_mut().for_each(|one| move_expr(path, one)),
        StmtKind::Raise { error, cause } => {
            move_expr(path, error);
            cause.iter_mut().for_each(|one| move_expr(path, one));
        }

        StmtKind::Assign { ty, value, .. } => {
            ty.iter_mut().for_each(|ty| move_type(path, ty));
            move_expr(path, value);
        }
        StmtKind::Put { place, value }
        | StmtKind::Update { place, value, .. }
        | StmtKind::Unpack { target: place, rest: _, value } => {
            move_expr(path, place);
            move_expr(path, value);
        }

        StmtKind::Delete(value) | StmtKind::Value(value) => move_expr(path, value),
        StmtKind::Assert { condition, message } => {
            move_expr(path, condition);
            message.iter_mut().for_each(|one| move_expr(path, one));
        }
        _ => move_flow(path, line),
    }
}

/// Moves qualified names inside control-flow statements and inner functions.
fn move_flow(path: &str, line: &mut Stmt) {
    match &mut line.kind {
        StmtKind::If { branches, otherwise } => {
            for (cond, body) in branches {
                move_expr(path, cond);
                body.iter_mut().for_each(|one| move_stmt(path, one));
            }
            otherwise.iter_mut().for_each(|one| move_stmt(path, one));
        }
        StmtKind::While { condition, body } => {
            move_expr(path, condition);
            body.iter_mut().for_each(|one| move_stmt(path, one));
        }

        StmtKind::For { source, body, .. } => {
            move_expr(path, source);
            body.iter_mut().for_each(|one| move_stmt(path, one));
        }
        StmtKind::With { items, body } => {
            items.iter_mut().for_each(|item| move_expr(path, &mut item.value));
            body.iter_mut().for_each(|one| move_stmt(path, one));
        }

        StmtKind::Try { body, handlers, otherwise, finally } => {
            body.iter_mut().for_each(|one| move_stmt(path, one));
            for handler in handlers {
                handler.errors.iter_mut().for_each(|e| e.text = move_ref(path, &e.text));
                handler.body.iter_mut().for_each(|one| move_stmt(path, one));
            }
            otherwise.iter_mut().for_each(|one| move_stmt(path, one));
            finally.iter_mut().for_each(|one| move_stmt(path, one));
        }

        StmtKind::Match { subject, arms, .. } => {
            move_expr(path, subject);
            for arm in arms {
                move_case(path, &mut arm.case);
                arm.guard.iter_mut().for_each(|one| move_expr(path, one));
                arm.body.iter_mut().for_each(|one| move_stmt(path, one));
            }
        }
        StmtKind::Function(inner) => move_function(path, inner),
        _ => {}
    }
}

/// Moves qualified names inside an expression.
fn move_expr(path: &str, expr: &mut Expr) {
    match &mut expr.kind {
        ExprKind::Name(name) => *name = move_ref(path, name),
        ExprKind::Negate(inner) | ExprKind::Not(inner) => move_expr(path, inner),
        ExprKind::Attribute { of, .. } | ExprKind::IsNone { of, .. } => move_expr(path, of),
        ExprKind::Binary { left, right, .. } | ExprKind::Logic { left, right, .. } => {
            move_expr(path, left);
            move_expr(path, right);
        }

        ExprKind::Compare { first, rest } => {
            move_expr(path, first);
            rest.iter_mut().for_each(|(_, v)| move_expr(path, v));
        }
        ExprKind::Choice { condition, yes, no } => {
            [condition, yes, no].into_iter().for_each(|one| move_expr(path, one));
        }

        ExprKind::Rescue { value, how } => {
            move_expr(path, value);
            if let Rescue::Other(error) = how {
                move_expr(path, error);
            }
        }
        ExprKind::Call { callee, args } => {
            move_expr(path, callee);
            args.iter_mut().for_each(|arg| move_expr(path, &mut arg.value));
        }

        ExprKind::Lambda(lambda) => move_expr(path, &mut lambda.value),
        ExprKind::Index { of, at } => {
            move_expr(path, of);
            move_expr(path, at);
        }
        _ => move_collection(path, expr),
    }
}

/// Moves qualified names inside collection, comprehension, and format expressions.
fn move_collection(path: &str, expr: &mut Expr) {
    match &mut expr.kind {
        ExprKind::Slice { of, from, to, step } => {
            move_expr(path, of);
            from.iter_mut().chain(to).chain(step).for_each(|one| move_expr(path, one));
        }
        ExprKind::List(items) | ExprKind::Tuple(items) | ExprKind::Set(items) => {
            items.iter_mut().for_each(|one| move_expr(path, one));
        }

        ExprKind::Dict(entries) => entries.iter_mut().for_each(|(k, v)| {
            move_expr(path, k);
            move_expr(path, v);
        }),
        ExprKind::Comprehension(one)
        | ExprKind::Generator(one)
        | ExprKind::SetComprehension(one) => {
            move_each(path, &mut one.each);
            move_expr(path, &mut one.element);
        }

        ExprKind::DictComprehension(one) => {
            move_each(path, &mut one.each);
            move_expr(path, &mut one.key);
            move_expr(path, &mut one.value);
        }
        ExprKind::Format(parts) => parts.iter_mut().for_each(|part| {
            if let FormatPart::Value { value, .. } = part {
                move_expr(path, value);
            }
        }),
        _ => {}
    }
}

/// Moves qualified names inside a comprehension header.
fn move_each(path: &str, each: &mut Each) {
    move_expr(path, &mut each.source);
    each.conditions.iter_mut().for_each(|one| move_expr(path, one));
}

/// Moves qualified names inside a `match` case pattern.
fn move_case(path: &str, case: &mut Case) {
    match &mut case.kind {
        CaseKind::Value(value) => move_expr(path, value),
        CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
            all.iter_mut().for_each(|one| move_case(path, one));
        }

        CaseKind::Made { path: names, parts } => {
            if let Some(first) = names.first_mut() {
                first.text = move_ref(path, &first.text);
            }
            if let Some(parts) = parts {
                parts.iter_mut().for_each(|part| move_case(path, &mut part.case));
            }
        }
        CaseKind::As(inner, _) => move_case(path, inner),
        _ => {}
    }
}
