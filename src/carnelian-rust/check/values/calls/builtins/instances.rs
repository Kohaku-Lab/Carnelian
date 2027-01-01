//! Runtime tests for a missing value, an enum variant or a concrete type behind `any`.

use crate::check::checker::Checker;
use crate::check::near::bare_builtin;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree::{Arg, Expr as Written, ExprKind as Form};
use crate::types::builtins::Function;
use crate::types::{short, Type};

impl Checker {
    /// Whether this call means the builtin rather than an ordinary function.
    pub fn checks_type(&self, callee: &Written) -> bool {
        matches!(&callee.kind, Form::Name(name) if self.builtin_named(name) == Some(Function::IsInstance))
    }

    /// Checks that a runtime test can give either answer.
    pub(super) fn is_instance(&mut self, args: &[Arg], call: &Written) -> (ExprKind, Type) {
        let [Arg { name: None, value }, Arg { name: None, value: target }] = args else {
            let message = "`isinstance` needs a value and a type".to_owned();
            self.wrong_type(call.span, message, "how it is written", "isinstance(x, T)".to_owned());
            return self.broken();
        };
        let value = self.value(value).whole_union();
        if value.ty == Type::Broken {
            return self.broken();
        }

        if let Form::Attribute { of, name } = &target.kind {
            if let Form::Name(owner) = &of.kind {
                let owner = self.full(owner);
                if self.enums.contains_key(&owner) {
                    if self.variant_head(&owner, name).is_none() {
                        return self.broken();
                    }
                    if value.ty.bare().key() != Some(&owner) {
                        return self.fixed_test(false, call.span);
                    }
                    if value.ty == *value.ty.bare() && self.variants[&owner].len() == 1 {
                        return self.fixed_test(true, call.span);
                    }
                    let kind =
                        ExprKind::IsVariant { of: Box::new(value), variant: name.text.clone() };
                    return (kind, Type::Bool);
                }
            }
        }

        let Form::Name(name) = &target.kind else {
            let message = "the second argument must name a type or an enum variant".to_owned();
            self.wrong_type(target.span, message, "name a type", "isinstance(x, T)".to_owned());
            return self.broken();
        };
        self.instance_of(value, name, call.span)
    }

    /// Resolves a runtime type test or a case for a union member.
    pub fn test_type(&mut self, name: &str, span: Span) -> Option<Type> {
        let full = self.full(name);
        let ty = self.near_types.get(name).cloned().or_else(|| self.renamed_type(name, span));

        let target = if let Some(ty) = self.numbers.named(bare_builtin(name)).or(ty) {
            ty
        } else if self.classes.contains(&full) || self.enums.contains_key(&full) {
            self.own_type(&full)
        } else if self.traits.contains_key(&full) {
            Type::Any(full)
        } else {
            self.wrong(Kind::Type, span, format!("`{name}` does not name a type"));
            return None;
        };
        Some(target)
    }

    /// Checks whether the target is a possible type of the value.
    fn instance_of(&mut self, value: Expr, name: &str, span: Span) -> (ExprKind, Type) {
        let Some(target) = self.test_type(name, span) else { return self.broken() };
        let subject = value.ty.bare();
        if let Some(union) = subject.union() {
            if union.members.contains(&target) {
                self.union_tests.insert(span.start, (union.members.clone(), target.clone()));
                let kind = ExprKind::IsVariant { of: Box::new(value), variant: target.tag() };
                return (kind, Type::Bool);
            }
        }

        let value = self.test_subject(value);

        let subject = &value.ty.bare().clone();
        let same =
            *subject == target || target.key().is_some_and(|name| self.is_one_of(subject, name));
        if same && matches!(value.ty, Type::Maybe(_)) {
            return (ExprKind::IsNone { of: Box::new(value), is_not: true }, Type::Bool);
        }

        if !same && self.is_error_below(subject, &target, span) {
            return self.broken();
        }

        if !same && self.can_test_kind(subject, &target, span) {
            let kind = ExprKind::IsInstance { of: Box::new(value), target };
            return (kind, Type::Bool);
        }
        self.fixed_test(same, span)
    }

    /// Whether this asks an error for a kind of it, which is said then.
    fn is_error_below(&mut self, subject: &Type, target: &Type, span: Span) -> bool {
        let (Type::Class(of, _), Type::Class(kind, _)) = (subject, target) else { return false };
        if !of.is_error || !self.covers(&of.path, &kind.path) {
            return false;
        }

        let kind = short(&kind.path);
        let message = format!("an `except` finds out whether this is `{kind}`");
        self.wrong_type(span, message, "put one before this one", format!("except {kind} as e:"));
        true
    }

    /// A copied method still asks about the family, even when its receiver is a subclass.
    pub fn test_subject(&mut self, value: Expr) -> Expr {
        let is_me = matches!(value.kind, ExprKind::Local(var) if self.vars[var].name == "self");
        match self.kinds.top_of_me.clone().filter(|_| is_me) {
            Some(top) => {
                let top = self.own_type(&top);
                self.as_any(value, &top)
            }
            None => value,
        }
    }

    /// Records a possible runtime type question in an `isinstance` or a class pattern.
    pub fn can_test_kind(&mut self, subject: &Type, target: &Type, span: Span) -> bool {
        let of = match subject {
            Type::Any(of) => of.as_str(),
            Type::Class(of, _) if !of.is_error => of.path.as_str(),
            _ => return false,
        };
        if !self.is_one_of(target, of) || matches!(target, Type::Any(..)) {
            return false;
        }

        if matches!(target, Type::Class(..)) {
            self.kinds.tests.insert(span.start, target.clone());
            let both = [subject, target].into_iter().filter_map(Type::key);
            self.kinds.asked.used.extend(both.map(str::to_owned));
        }
        if target.has(&|ty| matches!(ty, Type::Param(_))) {
            self.wrong(Kind::Type, span, "a runtime type test needs a concrete type");
        }
        self.tests_types = true;
        true
    }

    /// Reports a test that cannot change the outcome.
    fn fixed_test(&mut self, result: bool, span: Span) -> (ExprKind, Type) {
        let result = if result { "True" } else { "False" };
        let message = format!("this `isinstance` test is always {result}");
        self.wrong_type(span, message, "replace the test", result.to_owned());
        self.broken()
    }
}
