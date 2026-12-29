//! Qualifying class declarations, methods, and statements before exporting a blueprint.
//!
//! Every `StmtKind` variant and field is listed explicitly (no `_ =>`, no `..`).

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use crate::check::checker::Checker;
use crate::check::near::blueprint::names::{
    bind_pattern, bind_target, qualify_bound, qualify_item_name, qualify_type,
};
use crate::check::near::blueprint::values::Qualify;
use crate::check::near::blueprint::{Blueprint, OWN};
use crate::source::SourceFile;
use crate::syntax::tree::{Arm, Class, Expr, Function, Handler, Stmt, StmtKind, WithItem};

/// Builds an exportable blueprint for a class of this file.
pub fn blueprint(checker: &Checker, class: &Class, source: Arc<SourceFile>) -> Blueprint {
    let mut copy = class.clone();
    copy.name.text = format!("{OWN}{}", class.name.text);

    let mut blocked = BTreeMap::new();
    let mut blocked_defaults = BTreeMap::new();
    let open: HashSet<String> = copy.generics.iter().map(|one| one.name.text.clone()).collect();

    qualify_bases(checker, &mut copy, &open, &mut blocked_defaults);
    qualify_consts(checker, &mut copy, &open, &mut blocked_defaults);
    qualify_fields(checker, &mut copy, &open, &mut blocked_defaults);

    for method in &mut copy.methods {
        let mut why = None;
        qualify_function(checker, method, &HashSet::new(), &open, &mut why);
        if let Some(reason) = why {
            blocked.insert(method.name.text.clone(), reason);
        }
    }

    Blueprint { class: copy, source, blocked, blocked_defaults }
}

/// Qualifies base classes (even private ones, so flattening reaches them) and base traits.
fn qualify_bases(
    checker: &Checker,
    copy: &mut Class,
    open: &HashSet<String>,
    blocked_defaults: &mut BTreeMap<String, String>,
) {
    for base in copy.bases.iter_mut().chain(&mut copy.added) {
        let full = checker.full(&base.name.text);
        if checker.classes.contains(&full) {
            base.name.text = if full.contains("::") { full } else { format!("{OWN}{full}") };
            continue;
        }
        let mut why = None;
        qualify_type(checker, base, open, &mut why);
        if let Some(reason) = why {
            blocked_defaults.insert(base.name.text.clone(), reason);
        }
    }
}

/// Qualifies class constant values.
fn qualify_consts(
    checker: &Checker,
    copy: &mut Class,
    open: &HashSet<String>,
    blocked_defaults: &mut BTreeMap<String, String>,
) {
    for one in &mut copy.consts {
        let mut why = None;
        let mut locals = HashSet::new();
        Qualify { checker, open, why: &mut why }.expr(&mut one.value, &mut locals);
        if let Some(reason) = why {
            blocked_defaults.insert(one.name.text.clone(), reason);
        }
    }
}

/// Qualifies field types and field defaults.
fn qualify_fields(
    checker: &Checker,
    copy: &mut Class,
    open: &HashSet<String>,
    blocked_defaults: &mut BTreeMap<String, String>,
) {
    for field in &mut copy.fields {
        let mut why = None;
        qualify_type(checker, &mut field.ty, open, &mut why);
        if let Some(default) = &mut field.default {
            let mut locals = HashSet::new();
            Qualify { checker, open, why: &mut why }.expr(default, &mut locals);
        }
        if let Some(reason) = why {
            blocked_defaults.insert(field.name.text.clone(), reason);
        }
    }
}

/// Qualifies one method or inner function, preserving outer local bindings.
fn qualify_function(
    checker: &Checker,
    func: &mut Function,
    outer_locals: &HashSet<String>,
    outer_open: &HashSet<String>,
    why: &mut Option<String>,
) {
    let mut open = outer_open.clone();
    open.extend(func.generics.iter().map(|one| one.name.text.clone()));
    for generic in &mut func.generics {
        generic.bounds.iter_mut().for_each(|b| qualify_bound(checker, b, &open, why));
    }

    if let Some(contract) = &mut func.contract {
        qualify_type(checker, contract, &open, why);
    }

    let mut locals = outer_locals.clone();
    if func.method_kind == crate::syntax::tree::MethodKind::Class {
        locals.insert("cls".to_owned());
    } else if func.method_kind == crate::syntax::tree::MethodKind::Instance {
        locals.extend(["self".to_owned(), "super".to_owned()]);
    }

    for param in &mut func.params {
        qualify_type(checker, &mut param.ty, &open, why);
        if let Some(default) = &mut param.default {
            let mut default_locals = outer_locals.clone();
            Qualify { checker, open: &open, why }.expr(default, &mut default_locals);
        }
        locals.insert(param.name.text.clone());
    }

    if let Some(gives) = &mut func.gives {
        qualify_type(checker, gives, &open, why);
    }
    func.raises.iter_mut().for_each(|e| qualify_item_name(checker, &mut e.text, why));
    Qualify { checker, open: &open, why }.block(&mut func.body, &mut locals);
}

impl Qualify<'_> {
    /// Qualifies statements in a block, tracking names bound locally.
    fn block(&mut self, lines: &mut [Stmt], locals: &mut HashSet<String>) {
        lines.iter_mut().for_each(|line| self.stmt(line, locals));
    }

    /// Qualifies one statement. Lists every `StmtKind` variant and field explicitly.
    fn stmt(&mut self, line: &mut Stmt, locals: &mut HashSet<String>) {
        match &mut line.kind {
            StmtKind::Pass | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Rust(_) => {
                self.why.get_or_insert_with(|| "has a `rust:` body".to_owned());
            }
            StmtKind::Return(one) => one.iter_mut().for_each(|v| self.expr(v, locals)),
            StmtKind::Delete(one) | StmtKind::Value(one) => self.expr(one, locals),

            StmtKind::Raise { error, cause } => self.two_opt(error, cause, locals),
            StmtKind::Assert { condition, message } => self.two_opt(condition, message, locals),
            StmtKind::Put { place, value } | StmtKind::Update { place, op: _, value } => {
                self.expr(place, locals);
                self.expr(value, locals);
            }

            StmtKind::Assign { name, ty, value } => {
                ty.iter_mut().for_each(|t| qualify_type(self.checker, t, self.open, self.why));
                self.expr(value, locals);
                locals.insert(name.text.clone());
            }
            StmtKind::Unpack { target, rest: _, value } => {
                self.expr(value, locals);
                bind_target(target, locals);
                self.expr(target, locals);
            }

            StmtKind::Function(inner) => {
                locals.insert(inner.name.text.clone());
                qualify_function(self.checker, inner, locals, self.open, self.why);
            }

            StmtKind::If { branches, otherwise } => self.if_stmt(branches, otherwise, locals),
            StmtKind::While { condition, body } => {
                self.expr(condition, locals);
                self.block(body, locals);
            }
            StmtKind::For { target, source, body } => {
                self.expr(source, locals);
                bind_pattern(target, locals);
                self.block(body, locals);
            }

            StmtKind::With { items, body } => self.with_stmt(items, body, locals),
            StmtKind::Try { body, handlers, otherwise, finally } => {
                self.try_stmt(body, handlers, otherwise, finally, locals);
            }
            StmtKind::Match { subject, arms, is_value: _ } => {
                self.match_stmt(subject, arms, locals);
            }
        }
    }

    /// Qualifies a mandatory expression followed by an optional one.
    fn two_opt(
        &mut self,
        first: &mut Expr,
        second: &mut Option<Expr>,
        locals: &mut HashSet<String>,
    ) {
        self.expr(first, locals);
        second.iter_mut().for_each(|v| self.expr(v, locals));
    }

    /// Qualifies `if`/`elif`/`else`, propagating names bound in conditions and branches.
    fn if_stmt(
        &mut self,
        branches: &mut [(Expr, Vec<Stmt>)],
        otherwise: &mut [Stmt],
        locals: &mut HashSet<String>,
    ) {
        let mut cond_locals = locals.clone();
        let mut merged = cond_locals.clone();

        for (cond, body) in branches {
            self.expr(cond, &mut cond_locals);
            let mut branch = cond_locals.clone();
            self.block(body, &mut branch);
            merged.extend(branch);
        }

        let mut branch = cond_locals;
        self.block(otherwise, &mut branch);
        merged.extend(branch);
        *locals = merged;
    }

    /// Qualifies `with` items and body, propagating bound names to subsequent lines.
    fn with_stmt(
        &mut self,
        items: &mut [WithItem],
        body: &mut [Stmt],
        locals: &mut HashSet<String>,
    ) {
        for item in items {
            self.expr(&mut item.value, locals);
            item.name.iter().for_each(|n| {
                locals.insert(n.text.clone());
            });
        }
        self.block(body, locals);
    }

    /// Qualifies `try`/`except`/`else`/`finally`, propagating bound names to subsequent lines.
    fn try_stmt(
        &mut self,
        body: &mut [Stmt],
        handlers: &mut [Handler],
        otherwise: &mut [Stmt],
        finally: &mut [Stmt],
        locals: &mut HashSet<String>,
    ) {
        let base = locals.clone();
        let mut tried = base.clone();
        self.block(body, &mut tried);
        let mut merged = tried.clone();

        for handler in handlers {
            handler
                .errors
                .iter_mut()
                .for_each(|e| qualify_item_name(self.checker, &mut e.text, self.why));
            let mut caught = base.clone();
            handler.name.iter().for_each(|n| {
                caught.insert(n.text.clone());
            });
            self.block(&mut handler.body, &mut caught);
            merged.extend(caught);
        }

        self.block(otherwise, &mut tried);
        merged.extend(tried);
        self.block(finally, &mut merged);
        *locals = merged;
    }

    /// Qualifies `match` arms, propagating names bound in any arm to subsequent lines.
    fn match_stmt(&mut self, subject: &mut Expr, arms: &mut [Arm], locals: &mut HashSet<String>) {
        self.expr(subject, locals);
        let base = locals.clone();
        let mut merged = base.clone();

        for arm in arms {
            let mut inner = base.clone();
            self.case(&mut arm.case, &mut inner);
            arm.guard.iter_mut().for_each(|g| self.expr(g, &mut inner));
            self.block(&mut arm.body, &mut inner);
            merged.extend(inner);
        }
        *locals = merged;
    }
}
