//! The types a receiver or an argument chooses through a trait's associated types.

use crate::check::checker::Checker;
use crate::check::crates::generics::{marked, unmarked};
use crate::check::crates::traits::{fits, with_types, DEEP};
use crate::check::declarations::Choice;
use crate::check::near::stored_type;
use crate::diagnostics::Kind;
use crate::imports::{Equality, Open, Shape};
use crate::program::{Expr, ExprKind, Op};
use crate::source::Span;
use crate::types::{Chosen, Size, Type};

impl Checker {
    /// The two operands consumed by a Rust operation.
    pub fn crate_operation(
        &mut self,
        op: Op,
        left: Expr,
        right: Expr,
        span: Span,
    ) -> (ExprKind, Type) {
        if op == Op::FloorDivide {
            let message = "`//` is not a Rust operator".to_owned();
            self.wrong_type(span, message, "use Rust division", "/".to_owned());
            return self.broken();
        }

        let Some((a, b, ty)) = self.operation(op, &left.ty, &right.ty) else {
            let message = format!("`{}` cannot combine {} and {}", op.mark(), left.ty, right.ty);
            self.wrong(Kind::Type, span, message);
            return self.broken();
        };
        let left = self.operand(left, a);
        let right = self.operand(right, b);
        (ExprKind::Arithmetic { op, left, right }, ty)
    }

    /// A checked conversion for a numeric operand, or an owned crate value.
    fn operand(&mut self, value: Expr, size: Option<Size>) -> Box<Expr> {
        let Some(size) = size else {
            self.hands_on(&value, value.span.end);
            return Box::new(value);
        };
        self.has_room(&value, size);
        let span = value.span;
        let kind = ExprKind::Narrowed(Box::new(value));
        Box::new(Expr { kind, ty: Type::Sized(size), span })
    }

    /// The result of unary negation for a crate value.
    pub fn rust_negative(&self, ty: &Type) -> Option<Type> {
        let (rule, chosen) = self.rule_for(ty, "std::ops::Neg", DEEP)?;
        self.operation_output(rule.associated.get("Output")?, &chosen)
    }

    /// The owned output type named by an operator implementation.
    fn operation_output(&self, output: &Shape, chosen: &Chosen) -> Option<Type> {
        if !matches!(output, Shape::Type(..) | Shape::Float | Shape::Open(_)) {
            return None;
        }
        let ty = self.type_of_shape(output, chosen)?;
        (ty.foreign_in(|one| one.borrows).is_none()).then_some(ty)
    }

    /// The exact Rust operand widths and result type for the two values.
    fn operation(
        &self,
        op: Op,
        left: &Type,
        right: &Type,
    ) -> Option<(Option<Size>, Option<Size>, Type)> {
        let path = match op {
            Op::Add => "std::ops::Add",
            Op::Subtract => "std::ops::Sub",
            Op::Multiply => "std::ops::Mul",
            Op::Divide => "std::ops::Div",
            Op::Remainder => "std::ops::Rem",
            _ => return None,
        };
        let mut converted = None;
        let rules = self.all_apis().flat_map(|api| &api.impls).filter(|r| r.of == path);

        for rule in rules {
            let Some(rhs) = rule.item.as_ref() else { continue };
            let Some(output) = rule.associated.get("Output") else { continue };
            let mut chosen = Chosen::new();
            let Some(a) = width(&rule.target, left, &mut chosen) else { continue };
            let Some(b) = width(rhs, right, &mut chosen) else { continue };

            if self.resolve_bounds(&rule.open, &mut chosen, DEEP).is_err()
                || !self.meets(&rule.open, &chosen, DEEP)
            {
                continue;
            }

            let Some(ty) = self.operation_output(output, &chosen) else { continue };
            if a.is_none() && b.is_none() {
                return Some((a, b, ty));
            }
            let found = (a, b, ty);
            if converted.as_ref().is_some_and(|first| first != &found) {
                return None;
            }
            converted = Some(found);
        }
        converted
    }

    /// What an argument's trait tells the call about its remaining parameters.
    pub fn infer_associated(&mut self, choice: &mut Choice, span: Span) {
        if choice.equations.is_empty() {
            return;
        }
        let mut chosen = unmarked(&choice.chosen);
        if let Err(why) = self.resolve_bounds(&choice.equations, &mut chosen, DEEP) {
            self.wrong(Kind::Type, span, why);
        }
        choice.chosen.extend(chosen.into_iter().map(|(name, ty)| (marked(&name), ty)));
    }

    /// Solves the equalities of all known parameters, including those learned from another equality.
    pub(super) fn resolve_bounds(
        &self,
        open: &[Open],
        chosen: &mut Chosen,
        depth: usize,
    ) -> Result<(), String> {
        loop {
            let before = chosen.len();
            for param in open.iter().filter(|p| !p.equalities.is_empty()) {
                let Some(ty) = chosen.get(&param.name).cloned() else { continue };
                if ty == Type::Broken {
                    continue;
                }

                for eq in &param.equalities {
                    if eq.shape == Shape::Char && self.has_char_item(&ty, eq, depth) {
                        continue;
                    }
                    let made = self.associated(&ty, eq, depth);
                    if !made.is_some_and(|actual| fits(&eq.shape, &actual, chosen)) {
                        let path = format!("{}::{}", eq.owner, eq.name);
                        return Err(format!("{ty} does not have the required `{path}`"));
                    }
                }
            }
            if before == chosen.len() {
                return Ok(());
            }
        }
    }

    /// The exact Rust character item, before its conversion to a one-character text.
    fn has_char_item(&self, ty: &Type, eq: &Equality, depth: usize) -> bool {
        if depth == 0 || eq.name != "Item" || eq.owner != "std::iter::Iterator" {
            return false;
        }
        self.rule_for(ty, &eq.owner, depth).is_some_and(|(rule, _)| rule.item == Some(Shape::Char))
    }

    /// The exact type named by the implementation of the declaring trait.
    fn associated(&self, ty: &Type, eq: &Equality, depth: usize) -> Option<Type> {
        if depth == 0 {
            return None;
        }
        let (rule, chosen) = self.rule_for(ty, &eq.owner, depth)?;
        let item = match (eq.owner.as_str(), eq.name.as_str()) {
            ("std::iter::Iterator" | "std::iter::IntoIterator", "Item")
            | ("std::ops::Deref", "Target") => rule.item.as_ref()?,
            _ => rule.associated.get(&eq.name)?,
        };

        if let Shape::Open(name) = item {
            return chosen.get(name).cloned();
        }
        let resolved = with_types(item, &chosen);
        stored_type(&resolved, &Default::default()).or_else(|| match resolved {
            Shape::Type(..) => self.type_of_shape(&resolved, &Chosen::new()),
            _ => None,
        })
    }
}

/// Whether this operand fits, with the integer width required for a conversion.
fn width(shape: &Shape, ty: &Type, known: &mut Chosen) -> Option<Option<Size>> {
    if fits(shape, ty, known) {
        return Some(None);
    }
    match (shape, ty) {
        (Shape::Int(name), Type::Int) => Some(Some(Size::named(name)?)),
        _ => None,
    }
}
