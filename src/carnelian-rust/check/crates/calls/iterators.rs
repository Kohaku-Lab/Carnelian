//! Rust iterators and values that become iterators when the loop starts.

use crate::check::checker::Checker;
use crate::check::crates::calls::only_lent;
use crate::check::crates::traits::{with_types, DEEP};
use crate::imports::Shape;
use crate::program::{Expr, ExprKind};
use crate::types::{Chosen, Type};

impl Checker {
    /// The item of an iterator, or the item and conversion needed by `IntoIterator`.
    pub fn iteration(&self, value: &Expr) -> Option<(Shape, bool)> {
        if let Some(item) = opaque_item(value).or_else(|| self.item_shape(&value.ty)) {
            return Some((item, false));
        }
        value.ty.foreign()?;
        let (rule, known) = self.rule_for(&value.ty, "std::iter::IntoIterator", DEEP)?;
        Some((with_types(rule.item.as_ref()?, &known), true))
    }

    /// The item as the loop sees it, respecting any loan made by the iterator.
    pub fn item_type(&self, item: &Shape) -> Option<Type> {
        let item = match item {
            Shape::Fallible(item, _) => item.as_ref(),
            item => item,
        };
        let ty = self.type_of_shape(item, &Chosen::new())?;
        Some(only_lent(item, &ty))
    }

    /// Whether this Rust result must be consumed directly by a loop.
    pub fn must_iterate(&self, value: &Expr) -> bool {
        opaque_item(value).is_some() || self.item_shape(&value.ty).is_some()
    }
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
