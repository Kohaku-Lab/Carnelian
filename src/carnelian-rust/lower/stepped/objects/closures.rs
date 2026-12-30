//! A callable value with its own parameters, body and captured slots.

use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::lower::names::unused_name;
use crate::lower::stepped::Stepped;
use crate::lower::types::{handed_over, owned, read, viewed};
use crate::program::Mode;
use crate::steps::{Kind, Line, Slot};
use crate::types::Type;

impl<'s> Stepped<'s, '_> {
    /// A callback lent to a crate, or a shared callable that keeps the values its body names.
    pub(super) fn closure(
        &mut self,
        into: Slot,
        params: &[Slot],
        captures: &[Slot],

        lines: &'s [Line],
    ) -> StmtKind {
        let Type::Function(signature) = &self.body.slots[into].ty else {
            return StmtKind::Value(self.no_rust("a closure without a signature"));
        };
        let retained = self.body.slots[into].kind == Kind::Retained;
        let direct = self.is_own(into) && !retained;
        if !direct && !retained && signature.raises.is_some() {
            return StmtKind::Value(self.no_rust("a stored fallible callback"));
        }

        let mut bindings = Vec::new();
        let mut body = Vec::new();
        if !direct {
            for &slot in captures {
                self.capture(slot, &mut bindings, &mut body);
            }
        }

        let params = params
            .iter()
            .zip(&signature.takes)
            .map(|(&slot, arg)| {
                let ty = match &self.body.slots[slot] {
                    kept if kept.is_view => viewed(&arg.ty, kept.given.unwrap_or(Mode::Read)),
                    _ if direct && arg.is_own => handed_over(&arg.ty),
                    _ if arg.is_open => format!("&{}", owned(&arg.ty)),
                    _ => read(&arg.ty),
                };

                let name = self.name(slot);
                if !self.slots.is_used(slot) {
                    return format!("{}: {ty}", unused_name(&name));
                }
                if arg.is_open && arg.ty.is_plain() {
                    body.push(self.binding(slot, Expr::name(&name).deref()));
                }
                format!("{name}: {ty}")
            })
            .collect();

        let raises = signature.raises.as_deref().map(|name| self.low.error_type(name));
        let gives = self.callback_lines(lines, &mut body, &signature.gives, raises);
        let function = Expr::Function { params, gives, body };
        if direct {
            return self.first(into, function, false);
        }
        let function = Box::new(function);
        let stored = Expr::Stored { function, ty: None };

        let value = if retained { stored } else { Expr::call("std::rc::Rc::new", stored) };
        let made = if bindings.is_empty() {
            value
        } else {
            Expr::Block { body: bindings, value: Box::new(value) }
        };
        self.first(into, made, !retained)
    }

    /// Returns and failures in a callback belong to the callback itself.
    fn callback_lines(
        &mut self,
        lines: &'s [Line],
        body: &mut Vec<Stmt>,
        gives: &Type,
        raises: Option<String>,
    ) -> Option<String> {
        let frames = std::mem::take(&mut self.frames);

        let outside = std::mem::replace(&mut self.low.raises, raises);
        let several = std::mem::take(&mut self.low.raises_several);
        let result =
            self.low.raises.as_ref().map(|error| format!("Result<{}, {error}>", owned(gives)));
        let result = std::mem::replace(&mut self.low.result, result);
        let span = self.span;
        body.extend(self.lines(lines));

        self.span = span;
        self.low.raises = outside;
        self.low.raises_several = several;
        self.frames = frames;
        let result = std::mem::replace(&mut self.low.result, result);
        result.or_else(|| (*gives != Type::None).then(|| owned(gives)))
    }

    /// Capture owned values, restoring any borrowed parameter's representation inside the closure.
    fn capture(&mut self, slot: Slot, bindings: &mut Vec<Stmt>, body: &mut Vec<Stmt>) {
        let kept = &self.body.slots[self.slots.of(slot)];
        if kept.ty.is_plain() {
            return;
        }
        let value = self.kept(slot);
        bindings.push(self.binding(slot, value));

        if kept.given.is_some() {
            let name = Expr::Name(self.name(slot));
            let value = match kept.ty {
                Type::Str => name.method("as_str", vec![]),
                Type::Bytes => name.method("as_slice", vec![]),
                Type::Any(..) => name.method("as_ref", vec![]),
                _ => name.borrow(),
            };
            body.push(self.binding(slot, value));
        }
    }

    /// The local name of a slot in a closure.
    fn binding(&self, slot: Slot, value: Expr) -> Stmt {
        let name = self.name(slot);
        let kind = StmtKind::Let { mutable: false, name, ty: None, value: Some(value) };
        Stmt { kind, span: self.span }
    }
}
