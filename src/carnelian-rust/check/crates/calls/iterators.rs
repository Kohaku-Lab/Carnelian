//! Rust iterators and values that become iterators when the loop starts.

use crate::check::checker::Checker;
use crate::check::crates::calls::only_lent;
use crate::check::crates::traits::{with_types, DEEP};
use crate::imports::Shape;
use crate::program::{Expr, ExprKind};
use crate::types::Type;

impl Checker {
    /// The item of an iterator, or the item and conversion needed by `IntoIterator`.
    pub fn iteration(&self, value: &Expr) -> Option<(Shape, bool, Option<Type>)> {
        let of = value.ty.foreign()?;
        if let Some(item) = opaque_item(value) {
            let ty = of.args.first().cloned();
            return Some(iteration(item, false, ty));
        }

        for (path, convert) in [("std::iter::Iterator", false), ("std::iter::IntoIterator", true)] {
            let Some((rule, known)) = self.rule_for(&value.ty, path, DEEP) else { continue };
            let Some(item) = &rule.item else { continue };
            let ty = self.type_of_shape(item, &known);
            return Some(iteration(with_types(item, &known), convert, ty));
        }
        None
    }

    /// Whether this Rust result must be consumed directly by a loop.
    pub fn must_iterate(&self, value: &Expr) -> bool {
        opaque_item(value).is_some() || self.item_shape(&value.ty).is_some()
    }
}

/// The concrete language type of an item and its Rust representation, including any loan.
fn iteration(item: Shape, convert: bool, ty: Option<Type>) -> (Shape, bool, Option<Type>) {
    let gives = match &item {
        Shape::Fallible(inner, _) => inner.as_ref(),
        other => other,
    };
    let ty = ty.map(|ty| only_lent(gives, &ty));
    (item, convert, ty)
}

/// The item type of a call returning an unnamed iterator.
fn opaque_item(value: &Expr) -> Option<Shape> {
    match &value.kind {
        ExprKind::Rust(call) => match &call.gives {
            Shape::Iterator(item) => Some((**item).clone()),
            _ => None,
        },
        ExprKind::Handled { call, .. } => opaque_item(call),
        ExprKind::Hold { body, .. } => opaque_item(body),
        _ => None,
    }
}
