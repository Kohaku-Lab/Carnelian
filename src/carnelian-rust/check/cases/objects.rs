//! Class tests, the fields exposed by a match and what they tell the arm.

use crate::check::cases::parts::Found;
use crate::check::checker::Checker;
use crate::check::flow::canonical_place;
use crate::program::{Case, Expr, ExprKind};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Keep an inherited test of `self` in the same family as the original method.
    pub(super) fn match_subject(&mut self, value: Expr, arms: &[tree::Arm]) -> Expr {
        if self.kinds.top_of_me.is_some() && arms.iter().any(|arm| tests_kind(&arm.case)) {
            self.test_subject(value)
        } else {
            value
        }
    }

    /// A class pattern applied to a class or to one of its subclasses.
    pub(super) fn object_case(
        &mut self,
        case: &tree::Case,
        name: &tree::Name,
        parts: &[tree::CasePart],
        subject: &Type,
        found: &mut Found,
    ) -> Case {
        let Some(ty) = self.test_type(&name.text, name.span) else {
            return self.nameless(case, found);
        };
        let Type::Class(class, _) = &ty else {
            return self.other_case(case, &name.text, subject, found);
        };
        let Some(head) = self.heads.get(&class.path).cloned() else {
            return self.other_case(case, &name.text, subject, found);
        };

        if subject.key() == ty.key() && subject != &ty && !ty.has(&|t| matches!(t, Type::Param(_)))
        {
            return self.other_case(case, &name.text, subject, found);
        }

        let target = if self.is_one_of(subject, class) {
            None
        } else if self.can_test_kind(subject, &ty, name.span) {
            Some(ty.clone())
        } else {
            return self.other_case(case, &name.text, subject, found);
        };
        let Some(cases) = self.in_order(case, &name.text, &head, Some(parts)) else {
            return self.nameless(case, found);
        };

        let owner = target.as_ref().unwrap_or(subject);
        let mut fields = Vec::new();
        for (param, pattern) in head.params.iter().zip(cases) {
            let Some(pattern) = pattern else { continue };
            let field = tree::Name { text: param.name.clone(), span: pattern.span };
            let ty = self.inside(owner, &param.ty).held().clone();
            let part = self.field_case(owner, field, &ty, pattern, found);
            if !matches!(part, Case::Any) {
                fields.push((param.name.clone(), ty, part));
            }
        }

        Case::Object { target, fields }
    }

    /// A field capture has the same source as a read through the matched object.
    pub(super) fn field_case(
        &mut self,
        owner: &Type,
        field: tree::Name,
        ty: &Type,
        pattern: &tree::Case,
        found: &mut Found,
    ) -> Case {
        self.is_of_this_file(owner, &field);
        let parent = found.from.take();
        found.from = parent.as_ref().map(|source| {
            let of = as_object(source, owner);
            let kind = ExprKind::Field { of: Box::new(of), name: field.text };
            Expr { kind, ty: ty.clone(), span: field.span }
        });

        let inside = std::mem::replace(&mut found.is_inside, false);
        let part = self.case(pattern, ty, found);
        found.is_inside = inside;
        found.from = parent;
        part
    }

    /// What a type pattern says about its subject and any name for it.
    pub(super) fn narrow_case(&mut self, subject: &Expr, case: &Case) {
        match case {
            Case::Some(inner) => self.narrow_case(subject, inner),
            Case::As(inner, var) => {
                self.narrow_case(subject, inner);
                self.narrow_case(&self.local(*var, subject.span), inner);
            }
            Case::Variant { name, .. } => self.selected(subject, name),

            Case::Object { target, fields } => {
                if let Some(place) = canonical_place(subject) {
                    let facts = self.state.known.entry(place).or_default();
                    facts.present = true;
                    if let Some(ty) = target {
                        facts.kind = Some(ty.clone());
                    }
                }

                for (name, ty, part) in fields {
                    if !matches!(part, Case::Name(_)) {
                        let kind =
                            ExprKind::Field { of: Box::new(subject.clone()), name: name.clone() };
                        let field = Expr { kind, ty: ty.clone(), span: subject.span };
                        self.narrow_case(&field, part);
                    }
                }
            }

            Case::Either(sides) if matches!(subject.ty.bare(), Type::Class(..) | Type::Enum(_)) => {
                let before = self.state.clone();
                let mut end = None;
                for side in sides {
                    self.state = before.clone();
                    self.narrow_case(subject, side);
                    end.get_or_insert_with(|| self.state.clone()).meet(&self.state);
                }
                self.state = end.unwrap_or(before);
            }
            _ => {}
        }
    }
}

/// Whether an alternative tests the subject's type.
fn tests_kind(case: &tree::Case) -> bool {
    match &case.kind {
        tree::CaseKind::Made { .. } => true,
        tree::CaseKind::Either(all) => all.iter().any(tests_kind),
        tree::CaseKind::As(inner, _) => tests_kind(inner),
        _ => false,
    }
}

/// A possible class and just the fields that a pattern restricts.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Object {
    kinds: Vec<String>,
    fields: Vec<(String, Type)>,
}

impl Object {
    /// A wildcard asks about the declared class itself, not just its known subclasses.
    pub(super) fn of(checker: &Checker, subject: &Type, case: &Case) -> Option<Self> {
        let (ty, fields) = match case {
            Case::Any | Case::Name(_) => (subject, Vec::new()),
            Case::Object { target, fields } => {
                let tested = fields.iter().filter(|(_, _, c)| !takes_all(c));
                let columns = tested.map(|(n, t, _)| (n.clone(), t.clone())).collect();
                (target.as_ref().unwrap_or(subject), columns)
            }
            _ => return None,
        };

        let class = ty.key()?;
        let mut kinds = vec![class.to_owned()];
        kinds.extend(checker.classes_above(class).cloned());
        Some(Self { kinds, fields })
    }

    /// The column types for the existing pattern coverage check.
    pub(super) fn types(&self) -> Vec<Type> {
        self.fields.iter().map(|(_, t)| t.clone()).collect()
    }

    /// A prior pattern must admit this class and put no conditions on omitted fields.
    pub(super) fn parts<'a>(
        &self,
        target: Option<&Type>,
        fields: &'a [(String, Type, Case)],
    ) -> Option<Vec<&'a Case>> {
        if let Some(ty) = target {
            let key = ty.key()?;
            if !self.kinds.iter().any(|kind| kind == key) {
                return None;
            }
        }

        let mut parts = vec![&Case::Any; self.fields.len()];
        for (field, _, case) in fields {
            if !takes_all(case) {
                let column = self.fields.iter().position(|(name, _)| name == field)?;
                parts[column] = case;
            }
        }
        Some(parts)
    }
}

/// A name, a wildcard or another name for either of them.
fn takes_all(case: &Case) -> bool {
    match case {
        Case::Any | Case::Name(_) => true,
        Case::As(inner, _) => takes_all(inner),
        _ => false,
    }
}

/// The same object seen through the successful part of a type test.
fn as_object(source: &Expr, ty: &Type) -> Expr {
    if source.ty == *ty {
        return source.clone();
    }
    let kind = ExprKind::Known(Box::new(source.clone()));
    Expr { kind, ty: ty.clone(), span: source.span }
}
