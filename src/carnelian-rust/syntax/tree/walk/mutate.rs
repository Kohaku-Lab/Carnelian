//! Exhaustive mutable traversal of the syntax tree.
//!
//! Every variant and every field of every tree enum is listed explicitly (no `_ =>` or `..`), so
//! adding new syntax or a new field fails to compile until traversal handles it.

use crate::source::Span;
use crate::syntax::tree::walk::expr::{visit_case, visit_expr, visit_pattern};
use crate::syntax::tree::{
    Arm, Case, Class, Expr, Function, Handler, Name, Param, Pattern, Stmt, StmtKind, TypeForm,
    TypeName, WithItem,
};

/// Callbacks invoked while walking a syntax tree mutably.
pub trait VisitMut {
    /// Visits a source span.
    fn span(&mut self, _span: &mut Span) {}
    /// Visits a name token (default visits its span).
    fn name(&mut self, name: &mut Name) {
        self.span(&mut name.span);
    }
    /// Visits a name where it is given to something, such as a variable or a parameter.
    fn new_name(&mut self, name: &mut Name) {
        self.name(name);
    }
    /// Visits a written type before recursing into its children.
    fn type_name(&mut self, ty: &mut TypeName) {
        self.name(&mut ty.name);
    }
    /// Visits an expression before recursing into its children.
    fn expr(&mut self, expr: &mut Expr) {
        self.span(&mut expr.span);
    }
    /// Called after visiting an expression and all its children.
    fn leave_expr(&mut self, _expr: &mut Expr) {}
    /// Visits a statement before recursing into its children.
    fn stmt(&mut self, stmt: &mut Stmt) {
        self.span(&mut stmt.span);
    }
    /// Called after visiting a statement and all its children.
    fn leave_stmt(&mut self, _stmt: &mut Stmt) {}
    /// Visits a `match` case pattern before recursing into its children.
    fn case(&mut self, case: &mut Case) {
        self.span(&mut case.span);
    }
    /// Visits an error name in `raises` or `except`.
    fn error_name(&mut self, name: &mut Name) {
        self.name(name);
    }
}

/// Walks a class declaration mutably.
pub fn visit_class(class: &mut Class, visit: &mut impl VisitMut) {
    visit.name(&mut class.name);
    class.exported.iter_mut().for_each(|n| visit.name(n));
    class.derives.iter_mut().for_each(|n| visit.name(n));

    for generic in &mut class.generics {
        visit.name(&mut generic.name);
        generic.bounds.iter_mut().for_each(|b| visit_type(b, visit));
    }
    for base in class.bases.iter_mut().chain(&mut class.added) {
        visit_type(base, visit);
    }

    for one in &mut class.consts {
        visit.name(&mut one.name);
        one.others.iter_mut().for_each(|n| visit.name(n));
        one.ty.iter_mut().for_each(|t| visit_type(t, visit));
        visit_expr(&mut one.value, visit);
    }
    class.fields.iter_mut().for_each(|f| visit_param(f, visit));
    class.methods.iter_mut().for_each(|m| visit_function(m, visit));
    class.maker.iter_mut().for_each(|m| visit_function(m, visit));
}

/// Walks a function or method mutably.
pub fn visit_function(func: &mut Function, visit: &mut impl VisitMut) {
    func.decorators.iter_mut().for_each(|name| visit.name(name));
    visit.new_name(&mut func.name);
    func.exported.iter_mut().for_each(|n| visit.name(n));
    func.receiver.iter_mut().for_each(|r| visit.span(&mut r.span));
    func.contract.iter_mut().for_each(|c| visit_type(c, visit));

    for generic in &mut func.generics {
        visit.name(&mut generic.name);
        generic.bounds.iter_mut().for_each(|b| visit_type(b, visit));
    }
    func.params.iter_mut().for_each(|p| visit_param(p, visit));

    func.gives.iter_mut().for_each(|g| visit_type(g, visit));
    func.raises.iter_mut().for_each(|e| visit.error_name(e));
    func.body.iter_mut().for_each(|line| visit_stmt(line, visit));
}

/// Walks a parameter or field mutably.
fn visit_param(param: &mut Param, visit: &mut impl VisitMut) {
    let Param { mode: _, passing: _, name, ty, default } = param;
    visit.new_name(name);
    visit_type(ty, visit);
    default.iter_mut().for_each(|one| visit_expr(one, visit));
}

/// Walks a written type mutably.
pub fn visit_type(ty: &mut TypeName, visit: &mut impl VisitMut) {
    visit.type_name(ty);
    ty.args.iter_mut().for_each(|arg| visit_type(arg, visit));
    match &mut ty.form {
        TypeForm::Named | TypeForm::Any | TypeForm::Union | TypeForm::LeftOut => {}
        TypeForm::Iteration { raises, .. } => raises.iter_mut().for_each(|e| visit.error_name(e)),
        TypeForm::Function { gives, raises, .. } => {
            gives.iter_mut().for_each(|g| visit_type(g, visit));
            raises.iter_mut().for_each(|error| visit.error_name(error));
        }
    }
}

/// Walks a statement mutably.
pub fn visit_stmt(line: &mut Stmt, visit: &mut impl VisitMut) {
    visit.stmt(line);
    match &mut line.kind {
        StmtKind::Pass | StmtKind::Break | StmtKind::Continue => {}
        StmtKind::Yield(value) => visit_expr(value, visit),
        StmtKind::Return(value) => value.iter_mut().for_each(|one| visit_expr(one, visit)),
        StmtKind::Raise { error, cause } => {
            visit_expr(error, visit);
            cause.iter_mut().for_each(|one| visit_expr(one, visit));
        }

        StmtKind::Declare { name, ty } => {
            visit.new_name(name);
            visit_type(ty, visit);
        }
        StmtKind::Assign { name, ty, value } => {
            visit.new_name(name);
            ty.iter_mut().for_each(|ty| visit_type(ty, visit));
            visit_expr(value, visit);
        }

        StmtKind::Put { place, value }
        | StmtKind::Update { place, op: _, value }
        | StmtKind::Unpack { target: place, rest: _, value } => {
            visit_expr(place, visit);
            visit_expr(value, visit);
        }

        StmtKind::Chain { targets, value } => {
            visit_expr(value, visit);
            targets.iter_mut().for_each(|t| visit_pattern(t, visit));
        }
        StmtKind::Delete(value) | StmtKind::Value(value) => visit_expr(value, visit),
        StmtKind::Assert { condition, message } => {
            visit_expr(condition, visit);
            message.iter_mut().for_each(|one| visit_expr(one, visit));
        }
        StmtKind::Rust(lines) => lines.iter_mut().for_each(|one| visit.span(&mut one.span)),
        StmtKind::Function(inner) => visit_function(inner, visit),

        StmtKind::If { branches, otherwise } => visit_if(branches, otherwise, visit),
        StmtKind::While { condition, body } => visit_while(condition, body, visit),
        StmtKind::For { target, source, body } => visit_for(target, source, body, visit),
        StmtKind::With { items, body } => visit_with(items, body, visit),
        StmtKind::Together(body) => body.iter_mut().for_each(|line| visit_stmt(line, visit)),
        StmtKind::Try { body, handlers, otherwise, finally } => {
            visit_try(body, handlers, otherwise, finally, visit);
        }
        StmtKind::Match { subject, arms, is_value: _ } => visit_match(subject, arms, visit),
    }
    visit.leave_stmt(line);
}

/// Walks an `if`/`elif`/`else` statement mutably.
fn visit_if(branches: &mut [(Expr, Vec<Stmt>)], otherwise: &mut [Stmt], visit: &mut impl VisitMut) {
    for (cond, body) in branches {
        visit_expr(cond, visit);
        body.iter_mut().for_each(|one| visit_stmt(one, visit));
    }
    otherwise.iter_mut().for_each(|one| visit_stmt(one, visit));
}

/// Walks a `while` statement mutably.
fn visit_while(condition: &mut Expr, body: &mut [Stmt], visit: &mut impl VisitMut) {
    visit_expr(condition, visit);
    body.iter_mut().for_each(|one| visit_stmt(one, visit));
}

/// Walks a `for` statement mutably.
fn visit_for(
    target: &mut Pattern,
    source: &mut Expr,
    body: &mut [Stmt],
    visit: &mut impl VisitMut,
) {
    visit_pattern(target, visit);
    visit_expr(source, visit);
    body.iter_mut().for_each(|one| visit_stmt(one, visit));
}

/// Walks a `with` statement mutably.
fn visit_with(items: &mut [WithItem], body: &mut [Stmt], visit: &mut impl VisitMut) {
    for item in items {
        visit_expr(&mut item.value, visit);
        item.target.iter_mut().for_each(|t| visit_pattern(t, visit));
    }
    body.iter_mut().for_each(|one| visit_stmt(one, visit));
}

/// Walks a `try` statement mutably.
fn visit_try(
    body: &mut [Stmt],
    handlers: &mut [Handler],
    otherwise: &mut [Stmt],
    finally: &mut [Stmt],
    visit: &mut impl VisitMut,
) {
    body.iter_mut().for_each(|one| visit_stmt(one, visit));
    for handler in handlers {
        handler.errors.iter_mut().for_each(|e| visit.error_name(e));
        handler.name.iter_mut().for_each(|n| visit.new_name(n));
        handler.body.iter_mut().for_each(|one| visit_stmt(one, visit));
    }
    otherwise.iter_mut().for_each(|one| visit_stmt(one, visit));
    finally.iter_mut().for_each(|one| visit_stmt(one, visit));
}

/// Walks a `match` statement mutably.
fn visit_match(subject: &mut Expr, arms: &mut [Arm], visit: &mut impl VisitMut) {
    visit_expr(subject, visit);
    for arm in arms {
        visit_case(&mut arm.case, visit);
        arm.guard.iter_mut().for_each(|one| visit_expr(one, visit));
        arm.body.iter_mut().for_each(|one| visit_stmt(one, visit));
    }
}
