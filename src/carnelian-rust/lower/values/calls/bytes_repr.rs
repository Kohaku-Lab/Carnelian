//! Representations of `bytes` in Rust calls and formatted output.

use std::collections::HashSet;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::stepped::is_shared;
use crate::program::{self, by_steps, ExprKind};
use crate::types::{Size, Type};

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
        Type::Maybe(inner) => wrap_each(expr.method("as_ref", vec![]), inner),

        Type::List(inner) => wrap_iter(expr, inner, "collect::<Vec<_>>"),
        Type::Set(inner) => wrap_iter(expr, inner, "collect::<carnelian_std::Set<_>>"),

        Type::Dict(key, value) => {
            let pair = Expr::Tuple(vec![
                wrap_held(Expr::name("k"), key),
                wrap_held(Expr::name("v"), value),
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

/// Wraps what something else holds. An object is written while it is looked at.
pub fn wrap_held(expr: Expr, ty: &Type) -> Expr {
    if !(by_steps() && is_shared(ty) && has_bytes(ty)) {
        return wrap_bytes(expr, ty);
    }
    let items = wrap_bytes(expr.method("borrow", vec![]), ty).borrow();
    let text = Expr::Help { helper: Helper::Repr, args: vec![items] };
    Expr::Help { helper: Helper::ReprWritten, args: vec![text] }
}

/// Wraps what `map` gives, one after the other.
fn wrap_each(expr: Expr, inner: &Type) -> Expr {
    let value = Box::new(wrap_held(Expr::name("one"), inner));
    expr.method("map", vec![Expr::Closure { params: vec!["one".to_owned()], value }])
}

/// Wraps every element of a list or set holding `bytes`.
fn wrap_iter(expr: Expr, inner: &Type, collect: &str) -> Expr {
    wrap_each(expr.method("iter", vec![]), inner).method(collect, vec![])
}

/// Wraps every `bytes`-bearing slot of a tuple.
fn wrap_tuple(expr: Expr, parts: &[Type]) -> Expr {
    let elems = parts
        .iter()
        .enumerate()
        .map(|(at, part)| {
            let field = Expr::Field { of: Box::new(expr.clone()), name: at.to_string() };
            let borrowed = if part.is_plain() { field } else { field.borrow() };
            wrap_held(borrowed, part)
        })
        .collect();
    Expr::Tuple(elems)
}

impl Lowerer<'_> {
    /// Marks a custom-field error class for `crn::Repr` so `Display` matches regular classes.
    /// Errors holding only integer fields keep a single `write!` line since `{:?}` matches `Repr`.
    pub fn note_shown_error(&mut self, one: &program::Class) {
        let single_message = one.fields.len() == 1 && one.fields[0].name == "message";
        let all_ints = one.fields.iter().all(|f| {
            matches!(f.ty, Type::Int) || matches!(f.ty, Type::Sized(size) if size != Size::F32)
        });

        if one.is_error
            && !one.says.text
            && !one.fields.is_empty()
            && !single_message
            && !all_ints
            && one.fields.iter().all(|f| self.can_repr(&f.ty, &HashSet::new()))
        {
            self.is_shown(&Type::Class(one.name.clone(), Vec::new()));
        }
    }

    /// Whether every part of `ty` implements `crn::Repr`.
    fn can_repr(&self, ty: &Type, seen: &HashSet<String>) -> bool {
        !ty.has(&|one| match one {
            Type::Rust(_) | Type::Any(..) | Type::Function(_) | Type::None => true,
            Type::Class(id, _) if !self.shown.custom.contains(&id.path) => {
                let mut next = seen.clone();
                let fields = self.fields.get(&id.path).into_iter().flatten();
                next.insert(id.path.clone()) && fields.into_iter().any(|f| !self.can_repr(f, &next))
            }

            Type::Enum(of) if !seen.contains(&of.name) => {
                let mut next = seen.clone();
                next.insert(of.name.clone());
                self.variants
                    .iter()
                    .filter(|((owner, _), _)| owner == &of.name)
                    .flat_map(|(_, parts)| parts)
                    .any(|p| !self.can_repr(&p.ty, &next))
            }
            _ => false,
        })
    }

    /// Notes which `crn::Repr` helpers and type `Repr` impls a value of `ty` needs.
    pub fn is_shown(&mut self, ty: &Type) {
        if by_steps() && is_shared(ty) {
            self.needs(Helper::ReprShared);
            if has_bytes(ty) {
                self.needs(Helper::ReprWritten);
            }
        }

        match ty {
            Type::None => self.needs(Helper::ReprNone),
            Type::Int => self.needs(Helper::ReprInt),
            Type::Float => self.needs(Helper::ReprFloat),
            Type::Bool => self.needs(Helper::ReprBool),
            Type::Str => self.needs(Helper::ReprStr),

            Type::BigInt => self.needs(Helper::ReprBigInt),
            Type::Bytes => self.needs(Helper::ReprBytes),
            Type::Sized(Size::F32) => self.needs(Helper::ReprFloat32),
            Type::Sized(_) => self.needs(Helper::ReprSized),

            Type::List(item) => {
                self.needs(Helper::ReprList);
                self.is_shown(item);
            }
            Type::Maybe(item) => {
                self.needs(Helper::ReprOption);
                self.is_shown(item);
            }

            Type::Dict(key, value) => {
                self.needs(Helper::ReprDict);
                [key, value].into_iter().for_each(|one| self.is_shown(one));
            }

            Type::Set(item) => {
                self.needs(Helper::ReprSet);
                self.is_shown(item);
            }
            Type::Tuple(parts) => {
                self.needs(Helper::ReprTuple);
                parts.iter().for_each(|part| self.is_shown(part));
            }

            Type::Distinct(..) | Type::Enum(_) | Type::Class(..) => self.is_shown_named(ty),
            Type::Own(inner) => self.is_shown(inner),
            _ => {}
        }
    }

    /// Notes `crn::Repr` helpers for a named distinct, enum, or class type.
    fn is_shown_named(&mut self, ty: &Type) {
        match ty {
            Type::Distinct(name, base) => {
                self.needs(Helper::Repr);
                self.shown.distinct.insert(crate::lower::names::type_name(name));
                self.is_shown(base);
            }

            Type::Enum(one) if self.shown.types.insert(one.name.clone()) => {
                self.needs(Helper::Repr);
                if self.shown.custom.contains(&one.name) {
                    return;
                }
                let all = self.variants.iter().filter(|((of, _), _)| *of == one.name);
                let parts: Vec<Type> =
                    all.flat_map(|(_, parts)| parts).map(|part| part.ty.clone()).collect();
                parts.iter().for_each(|part| self.is_shown(part));
            }

            Type::Class(id, args) => {
                let name = &id.path;
                args.iter().for_each(|arg| self.is_shown(arg));
                if !self.shown.types.insert(name.clone()) {
                    return;
                }
                self.needs(Helper::Repr);
                if self.shown.custom.contains(name) || (name.contains("::") && args.is_empty()) {
                    return;
                }

                if self.boxed.fields.contains_key(name) {
                    self.needs(Helper::ReprBox);
                }
                let fields = self.fields.get(name).cloned().unwrap_or_default();
                fields.iter().for_each(|field| self.is_shown(field));
            }
            _ => {}
        }
    }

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
            let wrapped = wrap_each(arg, inner);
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
            return Some(wrap_each(arg, inner).borrow());
        }

        if matches!(value.ty, Type::Tuple(_)) && !matches!(value.kind, ExprKind::Local(_)) {
            return None;
        }
        let target =
            if matches!(value.ty, Type::Tuple(_)) { self.plain(value) } else { self.read(value) };
        Some(wrap_bytes(target, &value.ty).borrow())
    }
}
