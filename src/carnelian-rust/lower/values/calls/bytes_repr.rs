//! Representations of `bytes` in Rust calls and formatted output.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::program::{self, ExprKind};
use crate::types::Type;

impl Lowerer<'_> {
    /// A borrowed or copied fixed-size byte array for a Rust call.
    pub(super) fn byte_array(&mut self, inner: &program::Expr, borrowed: bool) -> Expr {
        let value = match inner.kind {
            ExprKind::Bytes(_) => self.plain(inner),
            _ => {
                let args = vec![self.read_exactly(inner), self.line(inner.span)];
                self.help(Helper::ByteArray, args)
            }
        };
        if borrowed {
            value
        } else {
            value.deref()
        }
    }
}

/// Whether `ty` is `bytes` or a container directly holding `bytes` outside classes and enums.
pub fn has_bytes(ty: &Type) -> bool {
    match ty {
        Type::Bytes => true,
        Type::Maybe(inner) | Type::List(inner) | Type::Set(inner) => has_bytes(inner),
        Type::Dict(key, value) => has_bytes(key) || has_bytes(value),
        Type::Tuple(parts) => parts.iter().any(has_bytes),
        _ => false,
    }
}

/// Wraps a borrowed value of type `ty` so every nested `bytes` uses `crn::Bytes`.
pub fn wrap_bytes(expr: Expr, ty: &Type) -> Expr {
    if !has_bytes(ty) {
        return expr;
    }

    match ty {
        Type::Bytes => Expr::Help { helper: Helper::ReprBytes, args: vec![expr] },
        Type::Maybe(inner) => {
            let body = wrap_bytes(Expr::name("one"), inner);
            let closure = Expr::Closure { params: vec!["one".to_owned()], value: Box::new(body) };
            expr.method("as_ref", vec![]).method("map", vec![closure])
        }

        Type::List(inner) => wrap_iter(expr, inner, "collect::<Vec<_>>"),
        Type::Set(inner) => wrap_iter(expr, inner, "collect::<carnelian_std::Set<_>>"),

        Type::Dict(key, value) => {
            let pair = Expr::Tuple(vec![
                wrap_bytes(Expr::name("k"), key),
                wrap_bytes(Expr::name("v"), value),
            ]);
            let closure =
                Expr::Closure { params: vec!["(k, v)".to_owned()], value: Box::new(pair) };
            expr.method("iter", vec![])
                .method("map", vec![closure])
                .method("collect::<carnelian_std::Dict<_, _>>", vec![])
        }

        Type::Tuple(parts) => wrap_tuple(expr, parts),
        _ => expr,
    }
}

/// Wraps every element of a list or set holding `bytes`.
fn wrap_iter(expr: Expr, inner: &Type, collect: &str) -> Expr {
    let body = wrap_bytes(Expr::name("one"), inner);
    let closure = Expr::Closure { params: vec!["one".to_owned()], value: Box::new(body) };
    expr.method("iter", vec![]).method("map", vec![closure]).method(collect, vec![])
}

/// Wraps every `bytes`-bearing slot of a tuple.
fn wrap_tuple(expr: Expr, parts: &[Type]) -> Expr {
    let elems = parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let field = Expr::Field { of: Box::new(expr.clone()), name: at.to_string() };
            let borrowed = if part.is_plain() { field } else { field.borrow() };
            wrap_bytes(borrowed, part)
        })
        .collect();
    Expr::Tuple(elems)
}

impl Lowerer<'_> {
    /// Formats a value whose type directly contains `bytes` as Python `b'...'` text.
    pub(super) fn shown_bytes(&mut self, value: &program::Expr) -> Expr {
        self.is_shown(&value.ty);
        if value.ty == Type::Bytes {
            let arg = self.read_exactly(value);
            let wrapped = self.help(Helper::ReprBytes, vec![arg]);
            return self.help(Helper::Repr, vec![wrapped.borrow()]);
        }

        if let Type::Maybe(inner) = &value.ty {
            let arg = self.read(value);
            let body = wrap_bytes(Expr::name("one"), inner);
            let closure = Expr::Closure { params: vec!["one".to_owned()], value: Box::new(body) };
            let wrapped = arg.method("map", vec![closure]);
            return self.help(Helper::Repr, vec![wrapped.borrow()]);
        }

        if matches!(value.ty, Type::Tuple(_)) && !matches!(value.kind, ExprKind::Local(_)) {
            let name = self.plan.free("shown");
            let bind = StmtKind::Let {
                mutable: false,
                name: name.clone(),
                ty: None,
                value: Some(self.plain(value)),
            };
            let wrapped = wrap_bytes(Expr::Name(name), &value.ty);
            let call = self.help(Helper::Repr, vec![wrapped.borrow()]);
            return Expr::Block {
                body: vec![Stmt { kind: bind, span: value.span }],
                value: Box::new(call),
            };
        }

        let target =
            if matches!(value.ty, Type::Tuple(_)) { self.plain(value) } else { self.read(value) };
        let wrapped = wrap_bytes(target, &value.ty);
        self.help(Helper::Repr, vec![wrapped.borrow()])
    }

    /// Wraps an assertion operand that directly holds `bytes`, returning `None` if it needs a block.
    pub fn bytes_operand(&mut self, value: &program::Expr) -> Option<Expr> {
        if !has_bytes(&value.ty) {
            return None;
        }
        self.is_shown(&value.ty);

        if value.ty == Type::Bytes {
            let arg = self.read_exactly(value);
            return Some(self.help(Helper::ReprBytes, vec![arg]).borrow());
        }

        if let Type::Maybe(inner) = &value.ty {
            let arg = self.read(value);
            let body = wrap_bytes(Expr::name("one"), inner);
            let closure = Expr::Closure { params: vec!["one".to_owned()], value: Box::new(body) };
            return Some(arg.method("map", vec![closure]).borrow());
        }

        if matches!(value.ty, Type::Tuple(_)) && !matches!(value.kind, ExprKind::Local(_)) {
            return None;
        }
        let target =
            if matches!(value.ty, Type::Tuple(_)) { self.plain(value) } else { self.read(value) };
        Some(wrap_bytes(target, &value.ty).borrow())
    }
}
