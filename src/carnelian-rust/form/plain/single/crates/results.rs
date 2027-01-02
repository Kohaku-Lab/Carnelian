//! Success values, including the items between the start and end of an iterator.

use super::calls::target;
use super::conversions::{has_handle, mapped};
use crate::contracts::{from_rust, Conversion};
use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::homes::{From, Home};
use crate::imports::Shape;
use crate::program::Iteration;
use crate::steps::{Line, Slot};
use crate::types::{Signature, Type};

impl Plain<'_> {
    /// One operation on a handle to a producing function.
    pub(in crate::form::plain::single) fn iteration(
        &mut self,
        line: &Line,
        args: &[Slot],
        action: Iteration,
        into: Option<Slot>,
    ) -> Expr {
        let site = Expr::Text(self.places.site(line.span));
        let Type::Iterator(one) = &self.body.slots[args[0]].ty else { unreachable!() };
        let source = self.given(line, 0);
        let result = match action {
            Iteration::Next => source.method("required", vec![site]),
            Iteration::Default => source.method("or_default", vec![site, self.given(line, 1)]),
            Iteration::Optional => source.method("advance", vec![site]),
            Iteration::Close => source.method("close", vec![]),
            Iteration::Release => source.method("release", vec![]),
            Iteration::Widen => {
                let Some(into) = into else { return source };
                let Type::Iterator(to) = &self.body.slots[into].ty else { return source };
                if one.failure == to.failure {
                    return source;
                }
                let convert = self.map_iterator_error(one, to);
                return source.method("map_error", vec![Expr::name(&convert)]);
            }
        };

        let mut result =
            if one.raises.is_empty() { result.method("unwrap", vec![]) } else { result };
        if action == Iteration::Optional && matches!(one.gives, Type::Maybe(_)) {
            result = if one.raises.is_empty() {
                result.method("flatten", vec![])
            } else {
                result.method("map", vec![Expr::name("Option::flatten")])
            };
        }
        result
    }

    /// The function that turns the errors of one iterator into those of another.
    fn map_iterator_error(&self, from: &Signature, to: &Signature) -> String {
        let Some(first) = &from.failure else { return "|never| match never {}".to_owned() };
        let target = to.failure.as_deref().expect("a wider set");
        let variant = |set: &str, error: &str| {
            let case = self.errors.cases(set).iter().find(|(one, _)| one == error);
            match case {
                Some((_, name)) => format!("{set}::{name}"),
                None => String::new(),
            }
        };

        let arm = |error: &String| {
            let source = variant(first, error);
            let above = to.raises.iter().find(|one| self.program.is_below(error, one));
            let above = above.unwrap_or(error);
            let dest = variant(target, above);

            let value = if error == "ParseError" {
                let module = target.rsplit_once("::").map_or("crn", |(path, _)| path);
                format!("{module}::ParseError::from(value)")
            } else if above != error {
                format!("{}::from(value)", self.errors.type_of(self.program, above))
            } else {
                "value".to_owned()
            };

            let result = if dest.is_empty() { value } else { format!("{dest}({value})") };
            if source.is_empty() {
                result
            } else {
                format!("{source}(value) => {result}")
            }
        };

        if let [error] = from.raises.as_slice() {
            return format!("|value| {}", arm(error));
        }
        let arms = from.raises.iter().map(arm).collect::<Vec<_>>().join(", ");
        format!("|error| match error {{ {arms} }}")
    }

    /// The next item, keeping an exhausted iterator distinct from one that yielded an error.
    pub(in crate::form::plain::single) fn next(
        &mut self,
        line: &Line,
        args: &[Slot],
        item: Option<&Shape>,
        fails: bool,
    ) -> Expr {
        let [_] = args else { return self.no_rust("an iterator without its source") };
        let mut value = self.given(line, 0).receiver().method("next", vec![]);
        if fails {
            value = value.method("transpose", vec![]);
        }

        let (Some(slot), Some(item)) = (target(line), item) else { return value };
        if matches!(self.comes, From::Inside(_)) {
            return value;
        }
        let ty = &self.body.slots[slot].ty;
        let made = if fails {
            mapped(value, self.some_item(ty, item, Expr::name("one")))
        } else {
            self.some_item(ty, item, value)
        };
        self.note_crossing(&made, 0, slot);
        made
    }

    /// A successful call, immediately or as the `Ok` in a `Result`.
    pub(super) fn crate_result(
        &mut self,
        slot: Slot,
        value: Expr,
        shape: &Shape,
        fails: bool,
    ) -> Expr {
        let ty = &self.body.slots[slot].ty;
        if matches!(value, Expr::Field { .. }) && matches!(ty, Type::Str | Type::Bytes) {
            return value.borrow();
        }

        if self.homes.kinds[slot] == Home::Own {
            if matches!(shape, Shape::Maybe(item) if matches!(**item, Shape::Type(..))) {
                return value;
            }
            if matches!(shape, Shape::Items(_)) {
                return if fails {
                    mapped(value, Expr::name("one").method("to_vec", vec![]))
                } else {
                    value.method("to_vec", vec![])
                };
            }
        }

        let detached = ty.foreign().map_or_else(|| !ty.can_change(), |t| t.is_clone && !t.borrows);
        if (detached || matches!(shape, Shape::Items(_)))
            && borrowed(shape, ty)
            && !matches!(self.comes, From::Inside(_))
        {
            return if fails {
                mapped(value, self.in_storage(shape, ty, Expr::name("one")))
            } else {
                self.in_storage(shape, ty, value)
            };
        }

        let lent = matches!(self.comes, From::Inside(_)) && !borrowed(shape, ty);
        if lent {
            self.comes = From::New;
        }

        if lent && matches!(self.homes.kinds[slot], Home::View(_)) {
            if fails {
                return self.no_rust("a fallible Rust value containing a loan");
            }

            if let (Shape::Maybe(item), Type::Maybe(element)) = (shape, ty) {
                if self.body.slots[slot].is_view {
                    return self.lent_option(item, value);
                }
                if borrowed(item, element) && element.foreign().is_some_and(|one| !one.is_clone) {
                    return value.borrow();
                }
            }
            return self.incoming(shape, ty, value).borrow();
        }

        if fails {
            let converted = self.incoming(shape, ty, Expr::name("one"));
            mapped(value, converted)
        } else {
            self.incoming(shape, ty, value)
        }
    }

    /// An optional borrow of a vector is a slice; other borrowed objects stay as they are.
    fn lent_option(&self, item: &Shape, value: Expr) -> Expr {
        if matches!(item, Shape::Seen(one) if matches!(**one, Shape::List(_))) {
            value.method("map", vec![Expr::name("Vec::as_slice")]).borrow()
        } else {
            value.borrow()
        }
    }

    /// The outer value, before the slot or containing collection chooses its representation.
    fn incoming(&mut self, shape: &Shape, ty: &Type, value: Expr) -> Expr {
        if matches!(ty, Type::Sized(_)) && matches!(shape, Shape::Int(_) | Shape::SmallFloat) {
            return value;
        }
        match from_rust(shape) {
            Conversion::Rust(rust) | Conversion::Slice { rust, .. } => self.converted(rust, value),
            Conversion::Reference(inner) if ty.is_plain() || inner.converted() => {
                self.incoming(inner, ty, value.deref())
            }
            Conversion::Reference(_) | Conversion::Iterator(_) => value,
            Conversion::Optional(item) => self.some_item(ty, item, value),

            Conversion::Vector(item) => {
                let Type::List(element) = ty else { return self.no_rust("a Rust vector result") };
                let body = self.in_storage(item, element, Expr::name("one"));
                if matches!(&body, Expr::Name(name) if name == "one") {
                    return value;
                }
                let iter = value.method("into_iter", vec![]);
                mapped(iter, body).method("collect::<Vec<_>>", vec![])
            }

            Conversion::Tuple(parts) => self.converted_tuple(value, ty, parts, Self::in_storage),
            Conversion::Fallible(item, _) => {
                let success = self.incoming(item, ty, Expr::name("one"));
                mapped(value, success)
            }
            Conversion::Callback(_) => self.no_rust("a callback returned by a Rust crate"),
            Conversion::Fit(_) | Conversion::Array { .. } | Conversion::Character => {
                self.no_rust("an input conversion on a Rust result")
            }
        }
    }

    /// The payload of an option, in its ordinary stored form.
    fn some_item(&mut self, ty: &Type, item: &Shape, value: Expr) -> Expr {
        let Type::Maybe(element) = ty else { return self.no_rust("an optional Rust result") };
        let body = self.in_storage(item, element, Expr::name("one"));
        mapped(value, body)
    }

    /// Data behind a pointer where the language stores an object, not a reference to a temporary.
    fn in_storage(&mut self, shape: &Shape, ty: &Type, value: Expr) -> Expr {
        if matches!(ty, Type::Own(_)) {
            return value;
        }
        let data = self.incoming(shape, ty, value);
        let data = if borrowed(shape, ty) {
            if ty.foreign().is_some_and(|one| !one.is_clone) {
                return self.no_rust("keeping a non-Clone borrowed Rust result");
            }
            data.method("to_owned", vec![])
        } else {
            data
        };

        if has_handle(ty) {
            self.behind(ty, data)
        } else {
            data
        }
    }
}

/// Whether the converted value is still a reference rather than data containing references.
fn borrowed(shape: &Shape, ty: &Type) -> bool {
    match shape {
        Shape::Seen(inner) => !ty.is_plain() && !inner.converted(),
        Shape::Text
        | Shape::Bytes
        | Shape::TypeRef(..)
        | Shape::TypeMut(..)
        | Shape::OpenRef(_)
        | Shape::Items(_) => true,
        _ => false,
    }
}
