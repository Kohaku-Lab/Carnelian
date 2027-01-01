//! What a class gives to classes in other files.

use std::collections::{BTreeMap, HashSet};

use crate::check::checker::Checker;
use crate::check::near::blueprint::names::Qualify;
use crate::check::near::blueprint::{Blueprint, OWN};
use crate::syntax::tree::{
    visit_case, visit_expr, visit_pattern, visit_type, Arm, Class, Expr, Function, Handler,
    MethodKind, Name, Stmt, StmtKind, TypeName, VisitMut, WithItem,
};

/// The blueprint of a class of this file.
pub fn blueprint(checker: &Checker, class: &Class) -> Blueprint {
    let mut copy = class.clone();
    copy.name.text.insert_str(0, OWN);

    let open = copy.generics.iter().map(|one| one.name.text.clone()).collect();
    let (locals, around) = (HashSet::new(), Vec::new());
    let mut pass = Qualify { checker, open, locals, around, why: None };
    let (mut blocked, mut blocked_defaults) = (BTreeMap::new(), BTreeMap::new());

    // A class above may be private, because the lines of a class below it reach that one, too.
    for base in copy.bases.iter_mut().chain(&mut copy.added) {
        let full = checker.full(&base.name.text);
        if checker.classes.contains(&full) {
            base.name.text = if full.contains("::") { full } else { format!("{OWN}{full}") };
        } else {
            visit_type(base, &mut pass);
            pass.note(&base.name.text, &mut blocked_defaults);
        }
    }

    for one in &mut copy.consts {
        visit_expr(&mut one.value, &mut pass);
        pass.note(&one.name.text, &mut blocked_defaults);
    }

    for field in &mut copy.fields {
        visit_type(&mut field.ty, &mut pass);
        field.default.iter_mut().for_each(|one| visit_expr(one, &mut pass));
        pass.note(&field.name.text, &mut blocked_defaults);
    }

    for method in &mut copy.methods {
        pass.function(method);
        pass.note(&method.name.text, &mut blocked);
    }

    Blueprint { class: copy, source: checker.own_source.clone(), blocked, blocked_defaults }
}

impl Qualify<'_> {
    /// Keeps the reason why the part with this name cannot go to another file, if there is one.
    fn note(&mut self, name: &str, blocked: &mut BTreeMap<String, String>) {
        blocked.extend(self.why.take().map(|why| (name.to_owned(), why)));
    }

    /// A method, or a function in one. What it gives a name ends with it.
    fn function(&mut self, function: &mut Function) {
        let (open, locals) = (self.open.clone(), self.locals.clone());
        self.open.extend(function.generics.iter().map(|one| one.name.text.clone()));

        // The bounds of the language are no names of a file.
        let bounds = function.generics.iter_mut().flat_map(|one| &mut one.bounds);
        bounds
            .filter(|one| !["Equal", "Ordered", "Key", "Shown"].contains(&one.name.text.as_str()))
            .for_each(|one| visit_type(one, self));

        // A default is worked out where the parameters have no value yet.
        for param in &mut function.params {
            visit_type(&mut param.ty, self);
            param.default.iter_mut().for_each(|one| visit_expr(one, self));
        }
        function.contract.iter_mut().for_each(|ty| visit_type(ty, self));
        function.gives.iter_mut().for_each(|ty| visit_type(ty, self));
        function.raises.iter_mut().for_each(|one| self.error_name(one));

        let own: &[&str] = match function.method_kind {
            MethodKind::Instance | MethodKind::Property => &["self", "super"],
            MethodKind::Class => &["cls"],
            MethodKind::Static => &[],
        };
        self.locals.extend(own.iter().map(|name| (*name).to_owned()));
        self.locals.extend(function.params.iter().map(|one| one.name.text.clone()));

        self.block(&mut function.body);
        (self.open, self.locals) = (open, locals);
    }

    /// The lines of a block.
    fn block(&mut self, lines: &mut [Stmt]) {
        lines.iter_mut().for_each(|line| self.line(line));
    }

    /// One of the ways that lines can go. The others do not know its names, and `after` them all are there.
    fn way(&mut self, after: &mut HashSet<String>, lines: impl FnOnce(&mut Self)) {
        let before = self.locals.clone();
        lines(self);
        after.extend(std::mem::replace(&mut self.locals, before));
    }

    /// Some values, in their order.
    fn values<'a>(&mut self, values: impl IntoIterator<Item = &'a mut Expr>) {
        values.into_iter().for_each(|one| visit_expr(one, self));
    }

    /// One line. A name that it gives means the new thing from the next value on.
    fn line(&mut self, line: &mut Stmt) {
        match &mut line.kind {
            StmtKind::Pass | StmtKind::Break | StmtKind::Continue => {}
            StmtKind::Rust(_) => self.blocks("has a `rust:` body".to_owned()),

            StmtKind::Return(value) => self.values(value),
            StmtKind::Delete(value) | StmtKind::Value(value) | StmtKind::Yield(value) => {
                self.values([value])
            }
            StmtKind::Raise { error, cause } => self.values(error.iter_mut().chain(cause)),
            StmtKind::Assert { condition: one, message: other } => {
                self.values([one].into_iter().chain(other));
            }
            StmtKind::Put { place, value } | StmtKind::Update { place, value, .. } => {
                self.values([place, value])
            }

            StmtKind::Declare { name, ty } => self.binding(name, Some(ty), None),
            StmtKind::Assign { name, ty, value } => self.binding(name, ty.as_mut(), Some(value)),
            StmtKind::Unpack { target, value, .. } => self.unpacked(target, value),
            StmtKind::Chain { targets, value } => {
                self.values([value]);
                targets.iter_mut().for_each(|t| visit_pattern(t, self));
            }

            StmtKind::Function(inner) => {
                self.new_name(&mut inner.name);
                self.function(inner);
            }

            StmtKind::While { condition, body } => {
                self.values([condition]);
                self.block(body);
            }
            StmtKind::For { target, source, body } => {
                self.values([source]);
                visit_pattern(target, self);
                self.block(body);
            }
            StmtKind::With { items, body } => self.held(items, body),
            StmtKind::Together(body) => self.block(body),

            StmtKind::If { branches, otherwise } => self.choice(branches, otherwise),
            StmtKind::Match { subject, arms, is_value: _ } => self.found(subject, arms),
            StmtKind::Try { body, handlers, otherwise, finally } => {
                self.attempt([body, otherwise], handlers);
                self.block(finally);
            }
        }
    }

    /// A local name begins after its annotation and any initial value.
    fn binding(&mut self, name: &mut Name, ty: Option<&mut TypeName>, value: Option<&mut Expr>) {
        if let Some(ty) = ty {
            visit_type(ty, self);
        }
        self.values(value);
        self.new_name(name);
    }

    /// An assignment to several names: its value, and then the names.
    fn unpacked(&mut self, target: &mut Expr, value: &mut Expr) {
        self.values([value]);
        self.locals.extend(target.leaves().into_iter().filter_map(Expr::name).map(str::to_owned));
        self.values([target]);
    }

    /// `with`, and the lines in it.
    fn held(&mut self, items: &mut [WithItem], body: &mut [Stmt]) {
        for item in items {
            self.values([&mut item.value]);
            item.target.iter_mut().for_each(|t| visit_pattern(t, self));
        }
        self.block(body);
    }

    /// `if`, with each `elif` and `else`.
    fn choice(&mut self, branches: &mut [(Expr, Vec<Stmt>)], otherwise: &mut [Stmt]) {
        let mut after = HashSet::new();
        for (condition, body) in branches {
            self.values([condition]);
            self.way(&mut after, |pass| pass.block(body));
        }

        self.way(&mut after, |pass| pass.block(otherwise));
        self.locals = after;
    }

    /// `match`, with its cases.
    fn found(&mut self, subject: &mut Expr, arms: &mut [Arm]) {
        self.values([subject]);
        let mut after = HashSet::new();
        for arm in arms {
            self.way(&mut after, |pass| {
                visit_case(&mut arm.case, pass);
                pass.values(&mut arm.guard);
                pass.block(&mut arm.body);
            });
        }
        self.locals = after;
    }

    /// The lines of a `try` with its `else`, and what catches their errors.
    fn attempt(&mut self, lines: [&mut Vec<Stmt>; 2], handlers: &mut [Handler]) {
        let mut after = HashSet::new();
        self.way(&mut after, |pass| lines.into_iter().for_each(|part| pass.block(part)));

        for handler in handlers {
            self.way(&mut after, |pass| {
                handler.errors.iter_mut().for_each(|one| pass.error_name(one));
                handler.name.iter_mut().for_each(|name| pass.new_name(name));
                pass.block(&mut handler.body);
            });
        }
        self.locals = after;
    }
}
