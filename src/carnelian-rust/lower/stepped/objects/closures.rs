//! A callable value with its own parameters, body and captured slots.

use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::stepped::Stepped;
use crate::lower::types::{owned, read};
use crate::steps::{Line, Slot};
use crate::types::Type;

impl<'s> Stepped<'s, '_> {
    /// Make a shared callable and keep the values its body names.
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
        if signature.raises.is_some() {
            return StmtKind::Value(self.no_rust("a fallible callback"));
        }

        let mut bindings = Vec::new();
        let mut body = Vec::new();
        for &slot in captures {
            self.capture(slot, &mut bindings, &mut body);
        }

        let params = params
            .iter()
            .zip(&signature.takes)
            .map(|(&slot, arg)| {
                let ty = if arg.is_open { format!("&{}", owned(&arg.ty)) } else { read(&arg.ty) };
                let name = self.name(slot);
                if arg.is_open && arg.ty.is_plain() {
                    body.push(self.binding(slot, Expr::name(&name).deref()));
                }
                format!("{name}: {ty}")
            })
            .collect();

        let frames = std::mem::take(&mut self.frames);
        let raises = self.low.raises.take();
        let span = self.span;
        body.extend(self.lines(lines));
        self.span = span;
        self.low.raises = raises;
        self.frames = frames;

        let gives = (signature.gives != Type::None).then(|| owned(&signature.gives));
        let function = Box::new(Expr::Function { params, gives, body });
        let stored = Expr::Stored { function, ty: None };
        let retained = self.body.slots[into].kind == crate::steps::Kind::Retained;
        let value = if retained { stored } else { Expr::call("std::rc::Rc::new", stored) };
        let made = if bindings.is_empty() {
            value
        } else {
            Expr::Block { body: bindings, value: Box::new(value) }
        };
        self.first(into, made, !retained)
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
