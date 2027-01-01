//! Runtime tests for a missing value, an enum variant or a concrete type behind `any`.

use crate::check::checker::Checker;
use crate::check::near::bare_builtin;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Logic};
use crate::source::Span;
use crate::syntax::tree::{Arg, Expr as Written, ExprKind as Form};
use crate::types::builtins::Function;
use crate::types::Type;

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

        if let Form::Tuple(types) = &target.kind {
            return self.any_instance(value, types, call.span);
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

    /// A tuple of types asks about one value, keeping each possible outcome for the branch.
    fn any_instance(&mut self, value: Expr, types: &[Written], span: Span) -> (ExprKind, Type) {
        let mut targets = Vec::new();
        for test in types {
            let Form::Name(name) = &test.kind else {
                let message = "each entry in an `isinstance` tuple must name a type";
                self.wrong(Kind::Type, test.span, message);
                return self.broken();
            };
            let Some(ty) = self.test_type(name, test.span) else { return self.broken() };
            if !targets.contains(&ty) {
                targets.push(ty);
            }
        }

        let Some(first) = targets.first() else { return self.fixed_test(false, span) };
        if targets.len() == 1 {
            return self.test_instance(value, first.clone(), span);
        }

        let value = self.test_subject(value);
        let subject = value.ty.bare();
        let members = subject.union().map(|one| one.members.as_slice());
        let members = members.or_else(|| subject.alternatives()).unwrap_or_default();

        for target in &targets {
            if subject.union().is_some() && members.contains(target) {
                continue;
            }
            if !self.can_test_kind(subject, target, span) {
                let message = format!("`{target}` is not a possible type of `{subject}`");
                self.wrong(Kind::Type, span, message);
                return self.broken();
            }
        }

        self.kinds.tests.remove(&span.start);
        self.union_tests.insert(span.start, (members.to_vec(), targets.clone()));
        self.once("subject", value, |_, of| {
            let mut tests = targets.into_iter().map(|target| asks(&of, target, span));
            let first = tests.next().unwrap();
            tests.fold(first, |left, right| {
                let (left, right) = (Box::new(left), Box::new(right));
                let kind = ExprKind::Logic { op: Logic::Or, left, right };
                Expr { kind, ty: Type::Bool, span }
            })
        })
    }

    /// Resolves a runtime type test or a case for a union member.
    pub fn test_type(&mut self, name: &str, span: Span) -> Option<Type> {
        let full = self.full(name);
        let ty = self.near_types.get(name).cloned().or_else(|| self.renamed_type(name, span));

        let target = if let Some(ty) = self.numbers.named(bare_builtin(name)).or(ty) {
            ty
        } else if let Some(error) = self.error_type(&full) {
            error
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
        self.test_instance(value, target, span)
    }

    /// A type question with its target already resolved.
    fn test_instance(&mut self, value: Expr, target: Type, span: Span) -> (ExprKind, Type) {
        let subject = value.ty.bare();
        if let Some(union) = subject.union() {
            if union.members.contains(&target) {
                self.union_tests.insert(span.start, (union.members.clone(), vec![target.clone()]));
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

        if !same && self.can_test_kind(subject, &target, span) {
            let kind = ExprKind::IsInstance { of: Box::new(value), target };
            return (kind, Type::Bool);
        }
        self.fixed_test(same, span)
    }

    /// A field with the same type on every class that passed a tuple test.
    pub fn common_field(
        &mut self,
        value: &Expr,
        field: &str,
        span: Span,
    ) -> Option<(ExprKind, Type)> {
        let place = crate::check::flow::canonical_place(value)?;
        let possible = &self.state.known.get(&place)?.possible;
        if possible.len() < 2 || matches!(value.ty, Type::Maybe(_)) {
            return None;
        }
        let ty = self.field_type(&possible[0], field)?;
        if !possible.iter().skip(1).all(|one| self.field_type(one, field).as_ref() == Some(&ty)) {
            return None;
        }

        let types = possible.clone();
        let ty = ty.held().clone();
        Some(self.once("subject", value.clone(), |_, of| {
            let read = |target: &Type| {
                let kind = ExprKind::Known(Box::new(of.clone()));
                let item = Expr { kind, ty: target.clone(), span };
                let kind = ExprKind::Field { of: Box::new(item), name: field.to_owned() };
                Expr { kind, ty: ty.clone(), span }
            };

            let (last, others) = types.split_last().unwrap();
            others.iter().rev().fold(read(last), |no, target| {
                let condition = Box::new(asks(&of, target.clone(), span));
                let (yes, no) = (Box::new(read(target)), Box::new(no));
                let kind = ExprKind::Choice { condition, yes, no };
                Expr { kind, ty: ty.clone(), span }
            })
        }))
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
        if let Type::Class(class, _) = subject {
            if class.is_error {
                return self.test_error(subject, target, span);
            }
        }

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

/// A runtime question about one member of a union or a class hierarchy.
fn asks(value: &Expr, target: Type, span: Span) -> Expr {
    let of = Box::new(value.clone());
    let kind = if value.ty.bare().union().is_some() {
        ExprKind::IsVariant { of, variant: target.tag() }
    } else {
        ExprKind::IsInstance { of, target }
    };
    Expr { kind, ty: Type::Bool, span }
}
