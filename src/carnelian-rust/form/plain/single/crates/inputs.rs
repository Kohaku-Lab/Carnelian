//! Rust inputs in their checked shapes, after the slots have been evaluated.

use super::conversions::{has_handle, mapped};
use crate::contracts::{crate_use, to_rust, Conversion, Use};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper};
use crate::homes::{is_object, Home, Layer};
use crate::imports::{Closure, Shape};
use crate::program::{self, ExprKind};
use crate::steps::Slot;
use crate::types::Type;

impl Plain<'_> {
    /// A Rust Copy value passed by value while the shared object stays in place.
    pub(super) fn copy_from_handle(&self, slot: Slot) -> bool {
        self.is_behind(slot) && self.body.slots[slot].ty.foreign().is_some_and(|ty| ty.is_copy)
    }

    /// One argument, including closures and literal-only Rust inputs.
    pub(super) fn crate_arg(
        &mut self,
        source: &program::Expr,
        shape: &Shape,
        slot: Slot,
        value: Expr,
    ) -> Expr {
        let ty = &self.body.slots[slot].ty;
        if matches!(shape, Shape::Maybe(_))
            && crate_use(shape) == Use::Take
            && has_handle(ty.bare())
        {
            let kind = self.homes.kinds[slot];
            let shared = matches!(
                kind,
                Home::Shared | Home::View(Layer::Pointer) | Home::Change(Layer::Pointer)
            );
            if shared && ty.bare().foreign().is_some_and(|one| one.is_copy) {
                let source = self.name(slot).method("as_ref", vec![]);
                return mapped(source, Expr::name("one").method("borrow", vec![]).deref());
            }
            return value;
        }

        if let Shape::Maybe(item) = shape {
            let owned = self.homes.kinds[slot] == Home::Own;
            return self.optional_input(item, ty, value, owned);
        }

        if matches!(shape, Shape::Type(..)) && self.copy_from_handle(slot) {
            return self.inside(slot).deref();
        }

        let direct = self.body.slots[slot].is_own;
        if let Shape::Function(one) = shape {
            if direct {
                return self.name(slot);
            }
            return callback(one, value);
        }

        // A string literal accepted by a static conversion is not a reference to a local String.
        if let (Shape::Text, ExprKind::Give(inner)) = (shape, &source.kind) {
            if let ExprKind::Text(text) = &inner.kind {
                return Expr::Written(vec![
                    Ok("{ let _ = ".into()),
                    Err(value),
                    Ok("; ".into()),
                    Err(Expr::Text(text.clone())),
                    Ok(" }".into()),
                ]);
            }
        }

        self.outgoing(shape, ty, value)
    }

    /// The value supplied to one Rust parameter or component.
    fn outgoing(&mut self, shape: &Shape, ty: &Type, value: Expr) -> Expr {
        match to_rust(shape) {
            Conversion::Rust(rust) => self.converted(rust, value),
            Conversion::Fit(size) if matches!(ty, Type::Sized(actual) if actual.name()==size) => {
                value
            }
            Conversion::Fit("f32") => self.small_float(value),
            Conversion::Fit(size) => self.sized(Helper::Fit, size.to_owned(), value),

            Conversion::Array { len, borrowed } => {
                let bytes = self.sized(Helper::ByteArray, len.to_string(), value);
                if borrowed {
                    bytes
                } else {
                    bytes.deref()
                }
            }

            Conversion::Character => value
                .method("chars", vec![])
                .method("next", vec![])
                .method("expect", vec![Expr::Text("a checked character".into())]),

            Conversion::Reference(inner)
                if ty.is_plain() || matches!(inner, Shape::OwnText | Shape::OwnBytes) =>
            {
                self.outgoing(inner, ty, value).borrow()
            }
            Conversion::Reference(_) | Conversion::Iterator(_) => value,

            Conversion::Slice { item, .. } => {
                if matches!(ty, Type::List(element) if has_handle(element) || item.converted()) {
                    return self.no_rust("borrowing a Rust slice with a different element type");
                }
                value
            }

            Conversion::Vector(item) => self.vector(item, ty, value),
            Conversion::Optional(item) => self.optional_input(item, ty, value, false),

            Conversion::Tuple(parts) => {
                let lent = !ty.is_plain() && matches!(crate_use(shape), Use::Look | Use::Change);
                self.converted_tuple(value, ty, parts, |this, shape, ty, part| {
                    let value = if lent && ty.is_plain() { part.deref() } else { part };
                    this.outgoing(shape, ty, value)
                })
            }
            Conversion::Callback(one) => callback(one, value),
            Conversion::Fallible(..) => self.no_rust("a fallible iterator item as an argument"),
        }
    }

    /// An option passed by value, by shared reference or by exclusive reference.
    fn optional_input(&mut self, item: &Shape, ty: &Type, value: Expr, owned: bool) -> Expr {
        let Type::Maybe(element) = ty else { return self.no_rust("a Rust optional argument") };
        let usage = crate_use(item);
        let shared = !owned && has_handle(element);
        let one = Expr::name("one");

        let source = match usage {
            Use::Take if shared => {
                let line = self.places.line(self.span);
                return mapped(value, self.help(Helper::TakeShared, vec![one, line]));
            }
            Use::Take | Use::Keep | Use::Reuse => value,
            Use::Look if ty.is_plain() && !item.is_reference() => value,
            _ => optional_borrow(value, shared, usage == Use::Change),
        };

        match item {
            Shape::Seen(_) | Shape::OpenRef(_) => source,
            Shape::Items(_) | Shape::Bytes => {
                source.method("map", vec![Expr::name("Vec::as_slice")])
            }
            Shape::Text => source.method("map", vec![Expr::name("String::as_str")]),
            _ => mapped(source, self.outgoing(item, element, one)),
        }
    }

    /// A checked integer or fixed-size byte array at this call site.
    fn sized(&mut self, helper: Helper, ty: String, value: Expr) -> Expr {
        self.needs(helper);
        let args = vec![value, self.places.line(self.span)];
        Expr::HelpAs { helper, ty, args }
    }

    /// A crate that takes a vector gets its own storage, not the original list.
    fn vector(&mut self, shape: &Shape, ty: &Type, value: Expr) -> Expr {
        let Type::List(item) = ty else {
            return self.no_rust("a Rust vector without an element type");
        };

        if matches!(shape, Shape::Open(_)) && is_object(item)
            || matches!(shape, Shape::OwnText | Shape::OwnBytes)
        {
            return value.receiver().method("to_vec", vec![]);
        }
        let by_value = matches!(shape, Shape::Type(..) | Shape::Open(_));
        if (has_handle(item) || by_value) && item.foreign().is_some_and(|one| !one.is_clone) {
            return self.no_rust("copying a non-Clone item into a Rust vector");
        }

        if by_value && !has_handle(item) {
            return value.receiver().method("to_vec", vec![]);
        }

        let one = Expr::name("one");
        let element = if has_handle(item) {
            one.method("borrow", vec![]).deref().method("clone", vec![])
        } else if item.is_plain() {
            one.deref()
        } else {
            one
        };

        let body = self.outgoing(shape, item, element);
        let iter = value.receiver().method("iter", vec![]);
        mapped(iter, body).method("collect::<Vec<_>>", vec![])
    }
}

/// The reference to an optional value, whether stored directly or behind a handle.
fn optional_borrow(value: Expr, shared: bool, changes: bool) -> Expr {
    let method = if changes && !shared { "as_mut" } else { "as_ref" };
    let source = value.receiver().method(method, vec![]);
    if !shared {
        return source;
    }

    let (borrow, view) =
        if changes { ("borrow_mut", "as_deref_mut") } else { ("borrow", "as_deref") };
    mapped(source, Expr::name("one").method(borrow, vec![])).method(view, vec![])
}

/// A stored function passed to a Rust callback parameter.
fn callback(one: &Closure, value: Expr) -> Expr {
    if !one.bounds.is_static {
        return value.method("as_ref", vec![]);
    }

    let params: Vec<_> = (0..one.takes.len()).map(|at| format!("arg{at}")).collect();
    let args = params.iter().cloned().map(Expr::Name).collect();
    let body = Expr::Call { function: "callback".into(), args };
    let closure = Expr::Closure { params, value: Box::new(body) };

    Expr::Written(vec![
        Ok("{ let callback = ".into()),
        Err(value),
        Ok("; ".into()),
        Err(Expr::Stored { function: Box::new(closure), ty: None }),
        Ok(" }".into()),
    ])
}
