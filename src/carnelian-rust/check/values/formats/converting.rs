//! A read-only template can supply another template if each alternative fits its holes.

use crate::check::checker::{Checker, Head};
use crate::check::values::collections::Part;
use crate::check::values::fitting::known;
use crate::diagnostics::Kind;
use crate::program::{Comprehension, Expr, ExprKind, Source};
use crate::types::Type;

impl Checker {
    /// Reads a saved template once. Only the two outer sequences are new.
    pub fn convert_template(&mut self, value: Expr, from: Type, to: &Type) -> Expr {
        let span = value.span;
        if matches!(from, Type::Maybe(_)) && !matches!(to, Type::Maybe(_)) {
            return self.bad_hole(&value, &Type::None, to);
        }

        let (kind, ty) = self.once("template", value, |checker, page| {
            let strings = sequence(&page, "strings", Type::Str);
            let ty = strings.ty.clone();
            let kind = ExprKind::Slice { of: Box::new(strings), from: None, to: None, step: None };
            let strings = Expr { kind, ty, span };

            let values = sequence(&page, "values", from.clone());
            let part = Part::of(from, &values);
            let (each, item) = checker.every_item(Source::List(values), &part, span);
            let element = checker.hole(item, to);
            let kind =
                ExprKind::Comprehension(Box::new(Comprehension { together: false, element, each }));
            let ty = Type::List(Box::new(to.clone()));
            let values = Expr { kind, ty, span };

            let (kind, ty) = Self::from_sequences(strings, values, to.clone());
            Expr { kind, ty, span }
        });
        Expr { kind, ty, span }
    }

    /// Absent values pass through and each union alternative takes its own conversion.
    fn hole(&mut self, item: Expr, to: &Type) -> Expr {
        let span = item.span;
        if matches!(item.ty, Type::Maybe(_)) {
            let kind = ExprKind::IsNone { of: Box::new(item.clone()), is_not: true };
            let condition = Expr { kind, ty: Type::Bool, span };
            let yes = self.hole(known(item), to);
            let no = Expr { kind: ExprKind::Nothing, ty: to.clone(), span };
            return choice(condition, yes, no, to);
        }

        let Some(union) = item.ty.union() else { return self.alternative(item, to) };
        let mut members = union.members.iter().rev();
        let Some(last) = members.next() else { return self.broken_at(span) };
        let member = |ty: &Type| {
            let kind = ExprKind::Known(Box::new(item.clone()));
            Expr { kind, ty: ty.clone(), span }
        };
        let mut result = self.alternative(member(last), to);

        for ty in members {
            let kind = ExprKind::IsVariant { of: Box::new(item.clone()), variant: ty.tag() };
            let condition = Expr { kind, ty: Type::Bool, span };
            let yes = self.alternative(member(ty), to);
            result = choice(condition, yes, result, to);
        }
        result
    }

    /// Conversions of individual holes are those of ordinary arguments.
    fn alternative(&mut self, item: Expr, to: &Type) -> Expr {
        let given = item.ty.clone();
        let fitted = self.fit(item, to);
        if to.takes(&fitted.ty) {
            fitted
        } else {
            self.bad_hole(&fitted, &given, to)
        }
    }

    /// A mutable call can change the objects in the original template, not the new sequences.
    pub fn template_place(value: &Expr) -> Option<&Expr> {
        value.ty.template_item()?;
        if let ExprKind::Hold { value: source, .. } = &value.kind {
            return source.ty.template_item().map(|_| source.as_ref());
        }

        let ExprKind::Make { args, .. } = &value.kind else { return None };
        let ExprKind::Slice { of, .. } = &args.first()?.kind else { return None };
        let ExprKind::Field { of, .. } = &of.kind else { return None };
        Some(of)
    }

    /// A result cannot outlive the temporary template lent to this call.
    pub fn check_template_loans(&mut self, head: &Head, args: &[Expr]) {
        let Some(lent) = self.lent_by(head) else { return };
        for i in lent.params {
            let Some(arg) = args.get(i) else { continue };
            if let Some(page) = temporary(arg) {
                let message = "this view would outlive the new template".to_owned();
                let fix = format!("page: {} = ...", page.ty);
                self.wrong_type(page.span, message, "name the new template first", fix);
            }
        }
    }

    /// Names the incompatible alternative rather than the opaque template class.
    fn bad_hole(&mut self, item: &Expr, given: &Type, to: &Type) -> Expr {
        let why = format!("the template can hold {given}, which does not fit {to}");
        self.wrong(Kind::Type, item.span, why);
        self.broken_at(item.span)
    }
}

/// A newly made template in a place that could supply the returned view.
fn temporary(arg: &Expr) -> Option<&Expr> {
    if let Some((_, borrowed)) = arg.lends() {
        return borrowed.into_iter().find_map(temporary);
    }

    match &arg.kind {
        ExprKind::Make { class, .. } if class == Type::TEMPLATE => Some(arg),
        ExprKind::Choice { yes, no, .. } => temporary(yes).or_else(|| temporary(no)),
        ExprKind::Index { of, .. } | ExprKind::Entry { of, .. } => temporary(of),
        ExprKind::Call { .. }
        | ExprKind::CallMethod { .. }
        | ExprKind::CallStatic(_)
        | ExprKind::CallValue { .. } => arg.ty.bare().template_item().map(|_| arg),
        _ => arg.children().into_iter().find_map(temporary),
    }
}

/// One of the two read-only sequences of a template.
fn sequence(page: &Expr, name: &str, item: Type) -> Expr {
    let kind = ExprKind::Field { of: Box::new(page.clone()), name: name.to_owned() };
    Expr { kind, ty: Type::List(Box::new(item)), span: page.span }
}

/// A conditional expression with two already checked alternatives.
fn choice(condition: Expr, yes: Expr, no: Expr, to: &Type) -> Expr {
    let span = condition.span;
    let kind =
        ExprKind::Choice { condition: Box::new(condition), yes: Box::new(yes), no: Box::new(no) };
    Expr { kind, ty: to.clone(), span }
}
