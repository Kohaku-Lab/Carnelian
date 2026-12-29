//! Qualifying expressions, comprehension clauses, and match cases inside class blueprints.
//!
//! Every `ExprKind` and `CaseKind` variant and field is listed explicitly (no `_ =>`, no `..`).

use std::collections::HashSet;

use crate::check::checker::Checker;
use crate::check::near::blueprint::names::{bind_pattern, qualify_item_name, qualify_value_name};
use crate::program::is_public;
use crate::syntax::tree::{Case, CaseKind, Each, Expr, ExprKind, FormatPart, Lambda, Name, Rescue};

/// Shared context while qualifying expressions inside a blueprint.
pub struct Qualify<'a> {
    pub checker: &'a Checker,
    pub open: &'a HashSet<String>,
    pub why: &'a mut Option<String>,
}

impl Qualify<'_> {
    /// Qualifies an expression. Lists every `ExprKind` variant and field explicitly.
    pub fn expr(&mut self, expr: &mut Expr, locals: &mut HashSet<String>) {
        match &mut expr.kind {
            ExprKind::Int(_) | ExprKind::Float(_) | ExprKind::Text(_) | ExprKind::Bytes(_) => {}
            ExprKind::Bool(_) | ExprKind::None | ExprKind::Name(_) => self.leaf(expr, locals),

            ExprKind::Bind { name, value } => {
                self.expr(value, locals);
                locals.insert(name.text.clone());
            }
            ExprKind::Unpacked { dict: _, value } => self.expr(value, locals),
            ExprKind::Negate(one)
            | ExprKind::Not(one)
            | ExprKind::IsNone { of: one, is_not: _ } => self.expr(one, locals),
            ExprKind::Attribute { of, name } => self.attr(of, name, locals),

            ExprKind::Binary { op: _, left, right }
            | ExprKind::Logic { op: _, left, right }
            | ExprKind::Index { of: left, at: right } => self.pair(left, right, locals),
            ExprKind::Compare { first, rest } => self.compare(first, rest, locals),
            ExprKind::Choice { condition, yes, no } => self.choice(condition, yes, no, locals),
            ExprKind::Rescue { value, how } => self.rescue(value, how, locals),

            ExprKind::Call { callee, args } => self.call(callee, args, locals),
            ExprKind::Lambda(lambda) => self.lambda(lambda, locals),
            ExprKind::Slice { of, from, to, step } => self.slice(of, [from, to, step], locals),
            ExprKind::List(all) | ExprKind::Tuple(all) | ExprKind::Set(all) => {
                self.many(all, locals);
            }

            ExprKind::Expanded { dict: _, parts } => {
                parts.iter_mut().for_each(|(_, part)| self.expr(part, locals));
            }
            ExprKind::Dict(all) => all.iter_mut().for_each(|(k, v)| self.pair(k, v, locals)),
            ExprKind::Comprehension(one)
            | ExprKind::Generator(one)
            | ExprKind::SetComprehension(one) => self.comprehension(one, locals),
            ExprKind::DictComprehension(one) => self.dict_comprehension(one, locals),
            ExprKind::Format(parts) => self.format(parts, locals),
        }
    }

    /// Qualifies a free name expression, leaving literals and locals untouched.
    fn leaf(&mut self, expr: &mut Expr, locals: &HashSet<String>) {
        if let ExprKind::Name(name) = &mut expr.kind {
            if !locals.contains(name) {
                qualify_value_name(self.checker, name, self.why);
            }
        }
    }

    /// Qualifies a conditional expression (`yes if condition else no`).
    fn choice(&mut self, c: &mut Expr, y: &mut Expr, n: &mut Expr, locals: &mut HashSet<String>) {
        self.many([c, y, n], locals);
    }

    /// Qualifies a list, set, or generator comprehension.
    fn comprehension(
        &mut self,
        one: &mut crate::syntax::tree::Comprehension,
        locals: &mut HashSet<String>,
    ) {
        let mut inner = self.each(&mut one.each, locals);
        self.expr(&mut one.element, &mut inner);
    }

    /// Qualifies a dict comprehension.
    fn dict_comprehension(
        &mut self,
        one: &mut crate::syntax::tree::DictComprehension,
        locals: &mut HashSet<String>,
    ) {
        let mut inner = self.each(&mut one.each, locals);
        self.pair(&mut one.key, &mut one.value, &mut inner);
    }

    /// Qualifies two expressions in order.
    fn pair(&mut self, left: &mut Expr, right: &mut Expr, locals: &mut HashSet<String>) {
        self.expr(left, locals);
        self.expr(right, locals);
    }

    /// Qualifies a sequence of expressions in order.
    fn many<'a>(
        &mut self,
        all: impl IntoIterator<Item = &'a mut Expr>,
        locals: &mut HashSet<String>,
    ) {
        all.into_iter().for_each(|one| self.expr(one, locals));
    }

    /// Qualifies a chained comparison.
    fn compare(
        &mut self,
        first: &mut Expr,
        rest: &mut [(crate::syntax::tree::Comparison, Expr)],
        locals: &mut HashSet<String>,
    ) {
        self.expr(first, locals);
        rest.iter_mut().for_each(|(_, v)| self.expr(v, locals));
    }

    /// Qualifies an attribute access, rejecting private names on objects other than `self` or `super()`.
    fn attr(&mut self, of: &mut Expr, name: &Name, locals: &mut HashSet<String>) {
        let is_super = matches!(
            &of.kind,
            ExprKind::Call { callee, args }
                if args.is_empty() && matches!(&callee.kind, ExprKind::Name(word) if word == "super")
        );
        let is_self_or_super =
            matches!(&of.kind, ExprKind::Name(word) if word == "self") || is_super;

        let is_private = !is_public(&name.text) && !name.text.starts_with("__");
        if is_private && !is_self_or_super {
            self.why.get_or_insert_with(|| {
                format!("accesses `{}`, which stays in its file", name.text)
            });
        }
        self.expr(of, locals);
    }

    /// Qualifies a rescue expression (`value or raise error`).
    fn rescue(&mut self, value: &mut Expr, how: &mut Rescue, locals: &mut HashSet<String>) {
        self.expr(value, locals);
        match how {
            Rescue::Pass | Rescue::Stop => {}
            Rescue::Other(error) => self.expr(error, locals),
        }
    }

    /// Qualifies a call expression and its arguments.
    fn call(
        &mut self,
        callee: &mut Expr,
        args: &mut [crate::syntax::tree::Arg],
        locals: &mut HashSet<String>,
    ) {
        self.expr(callee, locals);
        args.iter_mut().for_each(|arg| self.expr(&mut arg.value, locals));
    }

    /// Qualifies a lambda body with its parameters added to locals.
    fn lambda(&mut self, lambda: &mut Lambda, locals: &HashSet<String>) {
        let mut inner = locals.clone();
        lambda.params.iter().for_each(|p| {
            inner.insert(p.text.clone());
        });
        self.expr(&mut lambda.value, &mut inner);
    }

    /// Qualifies a slice expression.
    fn slice(
        &mut self,
        of: &mut Expr,
        ends: [&mut Option<Box<Expr>>; 3],
        locals: &mut HashSet<String>,
    ) {
        self.expr(of, locals);
        ends.into_iter().flatten().for_each(|one| self.expr(one, locals));
    }

    /// Qualifies interpolated values in a format string.
    fn format(&mut self, parts: &mut [FormatPart], locals: &mut HashSet<String>) {
        for part in parts {
            match part {
                FormatPart::Text(_) => {}
                FormatPart::Value { value, debug: _, repr: _, spec: _ } => self.expr(value, locals),
            }
        }
    }

    /// Qualifies a comprehension `for` chain recursively and returns the bound scope.
    fn each(&mut self, each: &mut Each, locals: &mut HashSet<String>) -> HashSet<String> {
        self.expr(&mut each.source, locals);
        let mut inner = locals.clone();
        bind_pattern(&each.target, &mut inner);
        each.conditions.iter_mut().for_each(|one| self.expr(one, &mut inner));

        match &mut each.next {
            Some(next) => self.each(next, &mut inner),
            None => inner,
        }
    }

    /// Qualifies a `match` case pattern and binds its introduced names.
    pub fn case(&mut self, case: &mut Case, locals: &mut HashSet<String>) {
        match &mut case.kind {
            CaseKind::Any | CaseKind::Rest(None) => {}
            CaseKind::Name(name) | CaseKind::Rest(Some(name)) => {
                locals.insert(name.text.clone());
            }
            CaseKind::Value(value) => self.expr(value, locals),

            CaseKind::List(all) | CaseKind::Tuple(all) | CaseKind::Either(all) => {
                all.iter_mut().for_each(|one| self.case(one, locals));
            }

            CaseKind::Made { path, parts } => {
                if let Some(first) = path.first_mut() {
                    qualify_item_name(self.checker, &mut first.text, self.why);
                }
                if let Some(parts) = parts {
                    parts.iter_mut().for_each(|p| self.case(&mut p.case, locals));
                }
            }

            CaseKind::As(inner, name) => {
                self.case(inner, locals);
                locals.insert(name.text.clone());
            }
        }
    }
}
