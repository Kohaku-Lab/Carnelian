//! Qualifying class declarations, methods, and statements before exporting a blueprint.

use std::collections::{BTreeMap, HashSet};

use crate::check::checker::Checker;
use crate::check::near::blueprint::values::{
    bind_pattern, bind_target, qualify_case, qualify_expr, qualify_item_name, qualify_type,
};
use crate::check::near::blueprint::{Blueprint, OWN};
use crate::syntax::tree::{Class, Function, Stmt, StmtKind};

/// Builds an exportable blueprint for a class of this file.
pub fn blueprint(checker: &Checker, class: &Class) -> Blueprint {
    let mut copy = class.clone();
    copy.name.text = format!("{OWN}{}", class.name.text);

    let mut blocked = BTreeMap::new();
    let mut blocked_defaults = BTreeMap::new();
    let open: HashSet<String> = copy.generics.iter().map(|one| one.name.text.clone()).collect();

    for base in copy.bases.iter_mut().chain(&mut copy.added) {
        let is_class = checker.classes.contains(&checker.full(&base.name.text));
        let mut why = None;
        qualify_type(checker, base, &open, &mut why);
        if !is_class {
            if let Some(reason) = why {
                blocked_defaults.insert(base.name.text.clone(), reason);
            }
        }
    }

    for field in &mut copy.fields {
        let mut why = None;
        qualify_type(checker, &mut field.ty, &open, &mut why);
        if let Some(default) = &mut field.default {
            qualify_expr(checker, default, &HashSet::new(), &open, &mut why);
        }
        if let Some(reason) = why {
            blocked_defaults.insert(field.name.text.clone(), reason);
        }
    }

    for method in &mut copy.methods {
        let mut why = None;
        qualify_function(checker, method, &open, &mut why);
        if let Some(reason) = why {
            blocked.insert(method.name.text.clone(), reason);
        }
    }

    Blueprint { class: copy, blocked, blocked_defaults }
}

/// Qualifies one method or inner function.
fn qualify_function(
    checker: &Checker,
    func: &mut Function,
    outer_open: &HashSet<String>,
    why: &mut Option<String>,
) {
    let mut open = outer_open.clone();
    open.extend(func.generics.iter().map(|one| one.name.text.clone()));

    if let Some(contract) = &mut func.contract {
        qualify_type(checker, contract, &open, why);
    }

    let mut locals: HashSet<String> = HashSet::from(["self".to_owned(), "super".to_owned()]);
    for param in &mut func.params {
        qualify_type(checker, &mut param.ty, &open, why);
        if let Some(default) = &mut param.default {
            qualify_expr(checker, default, &HashSet::new(), &open, why);
        }
        locals.insert(param.name.text.clone());
    }

    if let Some(gives) = &mut func.gives {
        qualify_type(checker, gives, &open, why);
    }
    for error in &mut func.raises {
        qualify_item_name(checker, &mut error.text, why);
    }
    qualify_block(checker, &mut func.body, &mut locals, &open, why);
}

/// Qualifies statements in a block, tracking names bound locally.
fn qualify_block(
    checker: &Checker,
    lines: &mut [Stmt],
    locals: &mut HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    for line in lines {
        qualify_stmt(checker, line, locals, open, why);
    }
}

/// Qualifies one statement.
fn qualify_stmt(
    checker: &Checker,
    line: &mut Stmt,
    locals: &mut HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut line.kind {
        StmtKind::Rust(_) => {
            why.get_or_insert_with(|| "has a `rust:` body".to_owned());
        }
        StmtKind::Return(value) => {
            value.iter_mut().for_each(|one| qualify_expr(checker, one, locals, open, why));
        }
        StmtKind::Raise { error, cause } => {
            qualify_expr(checker, error, locals, open, why);
            cause.iter_mut().for_each(|one| qualify_expr(checker, one, locals, open, why));
        }

        StmtKind::Assign { name, ty, value } => {
            if let Some(ty) = ty {
                qualify_type(checker, ty, open, why);
            }
            qualify_expr(checker, value, locals, open, why);
            locals.insert(name.text.clone());
        }
        StmtKind::Put { place, value } | StmtKind::Update { place, value, .. } => {
            qualify_expr(checker, place, locals, open, why);
            qualify_expr(checker, value, locals, open, why);
        }

        StmtKind::Unpack { target, rest: _, value } => {
            qualify_expr(checker, value, locals, open, why);
            bind_target(target, locals);
            qualify_expr(checker, target, locals, open, why);
        }
        StmtKind::Delete(value) | StmtKind::Value(value) => {
            qualify_expr(checker, value, locals, open, why);
        }
        StmtKind::Assert { condition, message } => {
            qualify_expr(checker, condition, locals, open, why);
            message.iter_mut().for_each(|one| qualify_expr(checker, one, locals, open, why));
        }

        _ => qualify_flow(checker, line, locals, open, why),
    }
}

/// Qualifies control-flow statements and inner functions.
fn qualify_flow(
    checker: &Checker,
    line: &mut Stmt,
    locals: &mut HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut line.kind {
        StmtKind::If { branches, otherwise } => {
            for (cond, body) in branches {
                qualify_expr(checker, cond, locals, open, why);
                qualify_block(checker, body, &mut locals.clone(), open, why);
            }
            qualify_block(checker, otherwise, &mut locals.clone(), open, why);
        }

        StmtKind::While { condition, body } => {
            qualify_expr(checker, condition, locals, open, why);
            qualify_block(checker, body, &mut locals.clone(), open, why);
        }
        StmtKind::For { target, source, body } => {
            qualify_expr(checker, source, locals, open, why);
            let mut inner = locals.clone();
            bind_pattern(target, &mut inner);
            qualify_block(checker, body, &mut inner, open, why);
        }

        StmtKind::With { items, body } => {
            let mut inner = locals.clone();
            for item in items {
                qualify_expr(checker, &mut item.value, &inner, open, why);
                item.name.iter().for_each(|n| {
                    inner.insert(n.text.clone());
                });
            }
            qualify_block(checker, body, &mut inner, open, why);
        }

        StmtKind::Function(inner) => {
            locals.insert(inner.name.text.clone());
            qualify_function(checker, inner, open, why);
        }
        _ => qualify_try_or_match(checker, line, locals, open, why),
    }
}

/// Qualifies `try` and `match` statements.
fn qualify_try_or_match(
    checker: &Checker,
    line: &mut Stmt,
    locals: &HashSet<String>,
    open: &HashSet<String>,
    why: &mut Option<String>,
) {
    match &mut line.kind {
        StmtKind::Try { body, handlers, otherwise, finally } => {
            qualify_block(checker, body, &mut locals.clone(), open, why);
            for handler in handlers {
                handler
                    .errors
                    .iter_mut()
                    .for_each(|e| qualify_item_name(checker, &mut e.text, why));

                let mut inner = locals.clone();
                handler.name.iter().for_each(|n| {
                    inner.insert(n.text.clone());
                });
                qualify_block(checker, &mut handler.body, &mut inner, open, why);
            }

            qualify_block(checker, otherwise, &mut locals.clone(), open, why);
            qualify_block(checker, finally, &mut locals.clone(), open, why);
        }

        StmtKind::Match { subject, arms, .. } => {
            qualify_expr(checker, subject, locals, open, why);
            for arm in arms {
                let mut inner = locals.clone();
                qualify_case(checker, &mut arm.case, &mut inner, open, why);
                arm.guard.iter_mut().for_each(|g| qualify_expr(checker, g, &inner, open, why));
                qualify_block(checker, &mut arm.body, &mut inner, open, why);
            }
        }
        _ => {}
    }
}
