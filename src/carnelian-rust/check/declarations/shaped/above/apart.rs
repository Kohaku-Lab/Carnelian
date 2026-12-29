//! Prefixing every local binding and use in an inlined parent `__init__` via `VisitMut`.
//!
//! Every variant and field is listed explicitly (no `_ =>` and no `..`).

use std::collections::BTreeSet;

use crate::syntax::tree::{
    visit_stmt, Case, CaseKind, Each, Expr, ExprKind, Function, Name, Pattern, Stmt, StmtKind,
    VisitMut,
};

/// Gives every local name of `function` a unique prefix so none collides with the subclass `__init__`.
pub fn apart(function: &mut Function, prefix: &str) {
    let mut own: BTreeSet<String> =
        function.params.iter().map(|one| one.name.text.clone()).collect();
    let mut collect = CollectNames(&mut own);
    function.body.iter_mut().for_each(|line| visit_stmt(line, &mut collect));

    let mut rename = RenameAll(&own, prefix);
    function.body.iter_mut().for_each(|line| visit_stmt(line, &mut rename));
}

/// Collects every local name bound anywhere inside an inlined `__init__`.
struct CollectNames<'a>(&'a mut BTreeSet<String>);

impl VisitMut for CollectNames<'_> {
    fn stmt(&mut self, stmt: &mut Stmt) {
        match &stmt.kind {
            StmtKind::Assign { name, ty: _, value: _ } => {
                self.0.insert(name.text.clone());
            }
            StmtKind::Unpack { target, rest: _, value: _ } => collect_target(target, self.0),
            StmtKind::For { target, source: _, body: _ } => collect_pattern(target, self.0),
            StmtKind::With { items, body: _ } => {
                items.iter().filter_map(|i| i.name.as_ref()).for_each(|n| {
                    self.0.insert(n.text.clone());
                });
            }

            StmtKind::Try { body: _, handlers, otherwise: _, finally: _ } => {
                handlers.iter().filter_map(|h| h.name.as_ref()).for_each(|n| {
                    self.0.insert(n.text.clone());
                });
            }
            StmtKind::Function(inner) => {
                self.0.insert(inner.name.text.clone());
            }

            StmtKind::Pass | StmtKind::Break | StmtKind::Continue | StmtKind::Return(_) => {}
            StmtKind::Raise { error: _, cause: _ }
            | StmtKind::Put { place: _, value: _ }
            | StmtKind::Update { place: _, op: _, value: _ }
            | StmtKind::Delete(_)
            | StmtKind::Assert { condition: _, message: _ } => {}

            StmtKind::If { branches: _, otherwise: _ }
            | StmtKind::While { condition: _, body: _ }
            | StmtKind::Match { subject: _, arms: _, is_value: _ }
            | StmtKind::Value(_)
            | StmtKind::Rust(_) => {}
        }
    }

    fn function(&mut self, func: &mut Function) {
        func.params.iter().for_each(|p| {
            self.0.insert(p.name.text.clone());
        });
    }

    fn each(&mut self, each: &mut Each) {
        collect_pattern(&each.target, self.0);
    }

    fn expr(&mut self, expr: &mut Expr) {
        match &expr.kind {
            ExprKind::Bind { name, value: _ } => {
                self.0.insert(name.text.clone());
            }
            ExprKind::Lambda(lambda) => lambda.params.iter().for_each(|p| {
                self.0.insert(p.text.clone());
            }),

            ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Bool(_)
            | ExprKind::None
            | ExprKind::Name(_) => {}

            ExprKind::Negate(_)
            | ExprKind::Not(_)
            | ExprKind::IsNone { of: _, is_not: _ }
            | ExprKind::Attribute { of: _, name: _ }
            | ExprKind::Binary { op: _, left: _, right: _ }
            | ExprKind::Logic { op: _, left: _, right: _ }
            | ExprKind::Compare { first: _, rest: _ } => {}

            ExprKind::Choice { condition: _, yes: _, no: _ }
            | ExprKind::Rescue { value: _, how: _ }
            | ExprKind::Call { callee: _, args: _ }
            | ExprKind::Unpacked { dict: _, value: _ }
            | ExprKind::Index { of: _, at: _ }
            | ExprKind::Slice { of: _, from: _, to: _, step: _ } => {}

            ExprKind::List(_)
            | ExprKind::Tuple(_)
            | ExprKind::Set(_)
            | ExprKind::Expanded { dict: _, parts: _ }
            | ExprKind::Dict(_)
            | ExprKind::Comprehension(_)
            | ExprKind::Generator(_)
            | ExprKind::SetComprehension(_)
            | ExprKind::DictComprehension(_)
            | ExprKind::Format(_) => {}
        }
    }

    fn case(&mut self, case: &mut Case) {
        match &case.kind {
            CaseKind::Name(name) | CaseKind::Rest(Some(name)) | CaseKind::As(_, name) => {
                self.0.insert(name.text.clone());
            }

            CaseKind::Any
            | CaseKind::Rest(None)
            | CaseKind::Value(_)
            | CaseKind::List(_)
            | CaseKind::Tuple(_)
            | CaseKind::Either(_)
            | CaseKind::Made { path: _, parts: _ } => {}
        }
    }
}

/// Renames every use and binder of names in `own` with `prefix`.
struct RenameAll<'a>(&'a BTreeSet<String>, &'a str);

impl RenameAll<'_> {
    /// Prefixes a name if it belongs to the inlined `__init__`.
    fn rename(&self, name: &mut Name) {
        if self.0.contains(&name.text) {
            name.text = format!("{}{}", self.1, name.text);
        }
    }
}

impl VisitMut for RenameAll<'_> {
    fn stmt(&mut self, stmt: &mut Stmt) {
        match &mut stmt.kind {
            StmtKind::Assign { name, ty: _, value: _ } => self.rename(name),
            StmtKind::For { target, source: _, body: _ } => rename_pattern(target, self.0, self.1),
            StmtKind::With { items, body: _ } => {
                items.iter_mut().filter_map(|i| i.name.as_mut()).for_each(|n| self.rename(n));
            }
            StmtKind::Try { body: _, handlers, otherwise: _, finally: _ } => {
                handlers.iter_mut().filter_map(|h| h.name.as_mut()).for_each(|n| self.rename(n));
            }
            StmtKind::Function(inner) => self.rename(&mut inner.name),

            StmtKind::Pass | StmtKind::Break | StmtKind::Continue | StmtKind::Return(_) => {}
            StmtKind::Raise { error: _, cause: _ }
            | StmtKind::Put { place: _, value: _ }
            | StmtKind::Update { place: _, op: _, value: _ }
            | StmtKind::Unpack { target: _, rest: _, value: _ }
            | StmtKind::Delete(_)
            | StmtKind::Assert { condition: _, message: _ } => {}

            StmtKind::If { branches: _, otherwise: _ }
            | StmtKind::While { condition: _, body: _ }
            | StmtKind::Match { subject: _, arms: _, is_value: _ }
            | StmtKind::Value(_)
            | StmtKind::Rust(_) => {}
        }
    }

    fn function(&mut self, func: &mut Function) {
        func.params.iter_mut().for_each(|p| self.rename(&mut p.name));
    }

    fn each(&mut self, each: &mut Each) {
        rename_pattern(&mut each.target, self.0, self.1);
    }

    fn expr(&mut self, expr: &mut Expr) {
        match &mut expr.kind {
            ExprKind::Name(name) if self.0.contains(name) => *name = format!("{}{name}", self.1),
            ExprKind::Bind { name, value: _ } => self.rename(name),
            ExprKind::Lambda(lambda) => lambda.params.iter_mut().for_each(|p| self.rename(p)),

            ExprKind::Name(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
            | ExprKind::Bool(_)
            | ExprKind::None => {}

            ExprKind::Negate(_)
            | ExprKind::Not(_)
            | ExprKind::IsNone { of: _, is_not: _ }
            | ExprKind::Attribute { of: _, name: _ }
            | ExprKind::Binary { op: _, left: _, right: _ }
            | ExprKind::Logic { op: _, left: _, right: _ }
            | ExprKind::Compare { first: _, rest: _ } => {}

            ExprKind::Choice { condition: _, yes: _, no: _ }
            | ExprKind::Rescue { value: _, how: _ }
            | ExprKind::Call { callee: _, args: _ }
            | ExprKind::Unpacked { dict: _, value: _ }
            | ExprKind::Index { of: _, at: _ }
            | ExprKind::Slice { of: _, from: _, to: _, step: _ } => {}

            ExprKind::List(_)
            | ExprKind::Tuple(_)
            | ExprKind::Set(_)
            | ExprKind::Expanded { dict: _, parts: _ }
            | ExprKind::Dict(_)
            | ExprKind::Comprehension(_)
            | ExprKind::Generator(_)
            | ExprKind::SetComprehension(_)
            | ExprKind::DictComprehension(_)
            | ExprKind::Format(_) => {}
        }
    }

    fn case(&mut self, case: &mut Case) {
        match &mut case.kind {
            CaseKind::Name(name) | CaseKind::Rest(Some(name)) | CaseKind::As(_, name) => {
                self.rename(name);
            }

            CaseKind::Any
            | CaseKind::Rest(None)
            | CaseKind::Value(_)
            | CaseKind::List(_)
            | CaseKind::Tuple(_)
            | CaseKind::Either(_)
            | CaseKind::Made { path: _, parts: _ } => {}
        }
    }
}

/// Collects plain variable names in an unpacking target.
fn collect_target(target: &Expr, found: &mut BTreeSet<String>) {
    match &target.kind {
        ExprKind::Name(name) => {
            found.insert(name.clone());
        }
        ExprKind::Tuple(parts) => parts.iter().for_each(|one| collect_target(one, found)),
        _ => {}
    }
}

/// Collects all names in a `for` / comprehension target pattern.
fn collect_pattern(pattern: &Pattern, found: &mut BTreeSet<String>) {
    pattern.names().into_iter().for_each(|n| {
        found.insert(n.text.clone());
    });
}

/// Renames matching names in a `for` / comprehension target pattern.
fn rename_pattern(pattern: &mut Pattern, own: &BTreeSet<String>, prefix: &str) {
    match pattern {
        Pattern::Name(name) if own.contains(&name.text) => {
            name.text = format!("{prefix}{}", name.text);
        }
        Pattern::Name(_) => {}
        Pattern::Several(parts) => parts.iter_mut().for_each(|p| rename_pattern(p, own, prefix)),
    }
}
