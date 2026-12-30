//! Which variables are needed as a whole somewhere.

use std::collections::HashSet;

use crate::program::{Each, Expr, ExprKind, Stmt, StmtKind, VarId, Variable};
use crate::types::builtins::{Function as Builtin, Method};
use crate::types::Type;

/// Whether a value is an object of the program, which holds no references.
fn is_object(value: &Expr) -> bool {
    matches!(value.ty, Type::Class(..) | Type::Enum(_))
}

/// The variables whose value is needed as a whole.
pub struct Copies<'a> {
    pub vars: &'a [Variable],
    pub found: HashSet<VarId>,
    /// The lists that are put in order.
    pub sorted: HashSet<VarId>,
    /// The lists whose items are joined into a text (`sep.join(list)`), requiring `&str` or `String`.
    pub joined: HashSet<VarId>,
}

impl Copies<'_> {
    /// Collects them from these lines and the blocks below them.
    pub fn block(&mut self, lines: &[Stmt]) {
        for line in lines {
            if let StmtKind::Put { place, .. } | StmtKind::Delete(place) = &line.kind {
                self.found.extend(place.root());
            }
            match &line.kind {
                StmtKind::For { each, .. } => self.each(each),
                StmtKind::Swap { of, .. } => self.found.extend(of.root()),
                _ => line.values().into_iter().for_each(|value| self.value(value, false)),
            }
            line.blocks().into_iter().for_each(|block| self.block(block));
        }
    }

    /// Collects them from what is gone through. A list whose items change has its own.
    fn each(&mut self, each: &Each) {
        let sources = each.source.values();
        if each.items.iter().any(|item| self.vars[*item].changes) {
            self.found.extend(sources.iter().filter_map(|source| source.root()));
        }

        sources.into_iter().for_each(|source| self.value(source, true));
        each.conditions.iter().for_each(|condition| self.value(condition, false));
    }

    /// Collects them from what is made of each item.
    fn made(&mut self, each: &Each, values: &[&Expr]) {
        each.levels().for_each(|level| self.each(level));
        values.iter().for_each(|value| self.value(value, false));
    }

    /// Collects them from a call that only looks at the objects that it is given.
    fn call(&mut self, call: &Expr) {
        for given in call.children() {
            self.value(given, is_object(given));
        }
    }

    /// Names kept by the arguments to a Rust method that borrows its receiver.
    fn borrowed_call(&mut self, call: &crate::program::RustCall) {
        if let Some(of) = &call.of {
            let read = of.root().is_some_and(|root| call.looks_into.contains(&root));
            self.value(of, read);
        }
        call.args.iter().for_each(|arg| self.value(arg, false));
    }

    /// Collects them from a value. `is_read` says that what is around it only looks at its items.
    fn value(&mut self, value: &Expr, is_read: bool) {
        // Only an order can change where there are references. The items cannot.
        if !matches!(value.kind, ExprKind::Sort(_)) {
            self.found.extend(value.changed().and_then(Expr::root));
        }

        match &value.kind {
            ExprKind::Local(var) if !is_read => {
                self.found.insert(*var);
            }

            ExprKind::Truth(of) => self.value(of, true),
            ExprKind::Field { of, .. } => self.value(of, is_read || is_object(of)),

            // An object that is only read stays where it is.
            ExprKind::Rust(call) if !call.looks_into.is_empty() => self.borrowed_call(call),
            ExprKind::CallMethod { changes: false, .. } => self.call(value),
            ExprKind::Call { function, .. } if !function.ends_with("::new") => self.call(value),

            ExprKind::Builtin { function: Builtin::Len, args } => self.value(&args[0], true),
            ExprKind::Method { method: Method::Join, of, args } if of.ty == Type::Str => {
                self.value(of, false);
                let root = args[0].root();
                self.joined.extend(root);
                self.value(&args[0], root.is_some());
            }

            ExprKind::Index { of, at } => {
                self.value(of, true);
                self.value(at, false);
            }
            ExprKind::Slice { of, from, to, step } => {
                self.value(of, is_read && step.is_none());
                from.iter().chain(to).chain(step).for_each(|end| self.value(end, false));
            }

            ExprKind::Comprehension(one) | ExprKind::SetComprehension(one) => {
                self.made(&one.each, &[&one.element]);
            }
            ExprKind::DictComprehension(one) => self.made(&one.each, &[&one.key, &one.value]),
            ExprKind::Test(one) => self.made(&one.each, &[&one.condition]),

            ExprKind::Sort(one) => {
                self.sorted.extend(one.list.root());
                self.value(&one.list, true);
                let key = one.key.iter().map(|key| &key.value);
                key.chain(&one.reverse).for_each(|inner| self.value(inner, false));
            }
            _ => value.children().into_iter().for_each(|child| self.value(child, false)),
        }
    }
}
