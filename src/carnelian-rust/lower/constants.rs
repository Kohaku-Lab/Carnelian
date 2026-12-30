//! Constants of a file, class or enum and the expressions that read them.

use crate::form::rust::{Const, Expr, StmtKind};
use crate::lower::declarations::Lowerer;
use crate::lower::names::{const_name, name, path};
use crate::lower::stepped::is_shared;
use crate::lower::types::owned;
use crate::lower::values::Rep;
use crate::program::{self, by_steps, is_public, ExprKind};
use crate::types::Type;

/// A reference to the one shared value held by a class or enum.
fn class_accessor(owner: &str, which: &str) -> Expr {
    let function = format!("{owner}::{}", name(&which.to_lowercase()));
    Expr::Call { function, args: Vec::new() }
}

impl Lowerer<'_> {
    /// Whether this constant contains a pointer tied to the thread that made it.
    pub(super) fn thread_local(&self, ty: &Type) -> bool {
        by_steps() && self.has_pointer(ty, &[])
    }

    /// Checks enum payloads as well as the types written in brackets.
    fn has_pointer(&self, ty: &Type, seen: &[String]) -> bool {
        ty.has(&|t| match t {
            Type::Enum(one) if !seen.contains(&one.name) => {
                let mut next = seen.to_vec();
                next.push(one.name.clone());
                let variants = self.variants.iter().filter(|((owner, _), _)| *owner == one.name);
                variants.flat_map(|(_, parts)| parts).any(|p| self.has_pointer(&p.ty, &next))
            }
            Type::Function(_) | Type::Any(..) => true,
            _ => is_shared(t) || self.is_handle(t),
        })
    }

    /// A folded constant or an initializer that runs on first use.
    pub fn constant(&mut self, one: &program::Const) -> Const {
        let ty = &one.value.ty;
        let is_made = !one.value.is_static_value();
        let thread_local = is_made && self.thread_local(ty);
        let (ty, value) = match ty {
            Type::Str if !is_made => ("&str".to_owned(), self.plain(&one.value)),
            Type::Bytes if !is_made => ("&[u8]".to_owned(), self.plain(&one.value)),
            _ if is_made => (owned(ty), self.initializer(one)),
            _ => (owned(ty), self.owned(&one.value)),
        };

        Const {
            public: is_public(&one.name),
            name: const_name(&one.name),
            ty,
            value,
            is_made,
            thread_local,
            for_python: false,
            is_forward: false,
            span: one.span,
        }
    }

    /// The expression of a lazy constant, checked like a function with no arguments.
    fn initializer(&mut self, one: &program::Const) -> Expr {
        if !by_steps() && one.vars.is_empty() {
            return self.owned(&one.value);
        }
        let kind = program::StmtKind::Return(Some(one.value.clone()));
        let init = program::Function {
            vars: one.vars.clone(),
            gives: one.value.ty.clone(),
            name: one.name.clone(),
            body: vec![program::Stmt { kind, span: one.span }],
            span: one.span,
            ..Default::default()
        };

        self.enters_function(&init, None);
        if !by_steps() {
            return self.owned(&one.value);
        }
        let mut body = self.stepped(&init);
        let last = match body.pop().map(|line| line.kind) {
            Some(StmtKind::Return(Some(value)) | StmtKind::Last(value)) => value,
            _ => unreachable!("a constant ends in a return"),
        };
        Expr::Block { body, value: Box::new(last) }
    }

    /// A constant of a class or an enum; container constants become lowercased associated methods.
    pub fn class_constant(&mut self, one: &program::Const) -> Const {
        let copies = self.copies.len();
        let mut made = self.constant(one);
        if made.is_made {
            made.name = name(&one.name.to_lowercase());

            // One from a class above is that one, and no copy of it.
            if let ExprKind::ClassConst { of, name: which, .. } = &one.value.kind {
                self.copies.truncate(copies);
                made.value = class_accessor(&self.owner_name(of), which);
                made.is_forward = true;
            }
        }
        made
    }

    /// The value of a name of the whole file.
    pub fn named_value(&self, one: &program::ConstRef, ty: &Type) -> (Expr, Rep) {
        let mut rust = path(&one.name, const_name);
        if by_steps() && !rust.contains("::") {
            rust.insert_str(0, "self::");
        }
        let made = Expr::Name(rust);
        if one.lazy && self.thread_local(ty) {
            let read = Expr::name("|value| (**value).clone()");
            return (made.method("with", vec![read]), Rep::New);
        }

        let value = if one.lazy { made.deref() } else { made };
        match ty {
            ty if ty.is_plain() => (value, Rep::Plain),
            _ if one.lazy => (value, Rep::Place),
            _ => (value, Rep::Slice),
        }
    }

    /// The value of a constant belonging to a class or an enum.
    pub fn class_const_value(&self, of: &str, which: &str, ty: &Type, lazy: bool) -> (Expr, Rep) {
        let owner = self.owner_name(of);
        if lazy {
            let call = class_accessor(&owner, which);
            if self.thread_local(ty) {
                return (call, Rep::New);
            }
            return if ty.is_plain() { (call.deref(), Rep::Plain) } else { (call, Rep::Ref) };
        }

        let made = Expr::Name(format!("{owner}::{}", const_name(which)));
        (made, if ty.is_plain() { Rep::Plain } else { Rep::Slice })
    }
}
