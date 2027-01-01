//! Data that can travel with a task without leaving a handle on the calling thread.

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, Param, Role};
use crate::source::Span;
use crate::types::Type;

impl Checker {
    /// Inputs travel with the task; the result has to travel back.
    pub(super) fn valid_task_inputs(&mut self, head: &Head, kind: &ExprKind, span: Span) -> bool {
        let ExprKind::Call { args, .. } = kind else { return false };
        for (arg, param) in args.iter().zip(&head.params) {
            if arg.ty.is_container() {
                if !self.container_input(arg, param, span) {
                    return false;
                }
                continue;
            }

            let read = matches!(&arg.kind, ExprKind::Own(inner) if matches!(inner.kind, ExprKind::View(_)));
            let borrowed = matches!(arg.ty, Type::Rust(_))
                && !matches!(arg.kind, ExprKind::Own(_) | ExprKind::Give(_));
            if borrowed
                || !self.task_data(&arg.ty)
                || read && !self.has_rust_trait(&arg.ty, "std::marker::Sync")
            {
                let name = &param.name;
                let why = format!("`{name}` cannot travel with this task; pass the numbers or text it needs instead");
                self.wrong(Kind::Type, span, why);
                return false;
            }
        }

        if head.gives.is_container() || !self.task_data(&head.gives) {
            let why = format!(
                "this task cannot return `{}` to the caller; return numbers or text instead",
                head.gives
            );
            self.wrong(Kind::Type, span, why);
            return false;
        }
        true
    }

    /// An explicit parameter takes ownership. A lifted capture borrows from the task's own copy.
    fn container_input(&mut self, arg: &Expr, param: &Param, span: Span) -> bool {
        let ExprKind::Own(inner) = &arg.kind else {
            let name = &param.name;
            let line = self.own_source.place(param.span.unwrap_or(span).start).line;
            let why = format!("`{name}` must go with the task, not borrow from the caller; on line {line} write `{name}: own {}`", param.ty);
            self.wrong(Kind::Type, arg.span, why);
            return false;
        };
        let mut source = &**inner;
        while let ExprKind::View(one) | ExprKind::Lend(one) = &source.kind {
            source = one;
        }
        self.send_container(source, span)
    }

    /// A task cannot move a collection while another name or the caller still owns it.
    pub fn send_container(&mut self, arg: &Expr, span: Span) -> bool {
        let ty = &arg.ty;
        let root = match arg.kind {
            ExprKind::Slice { .. } => None,
            _ => arg.root(),
        };

        let name = root.map(|id| self.vars[id].name.as_str()).unwrap_or("this value");
        let site = root.map(|id| self.vars[id].site).unwrap_or(arg.span.start);
        let line = self.own_source.place(site).line;

        if !self.task_data(ty) {
            let hint = match ty {
                Type::List(item) if matches!(**item, Type::Class(..)) => {
                    format!("write `{name}: list[own {item}]` on line {line}")
                }
                Type::Dict(key, item) if matches!(**item, Type::Class(..)) => {
                    format!("write `{name}: dict[{key}, own {item}]` on line {line}")
                }
                _ => "give the task just the numbers or text it needs".to_owned(),
            };

            let why = format!(
                "`{name}` contains objects that would still be shared with this thread; {hint}"
            );
            self.wrong(Kind::Type, span, why);
            return false;
        }

        let Some(id) = root else { return true };
        let var = &self.vars[id];
        if !matches!(var.role, Role::Local | Role::Waiting | Role::Param(Mode::Take))
            || var.has_alias
        {
            let hint = if matches!(var.role, Role::Param(Mode::Read | Mode::Mutable)) {
                format!("write `{name}: own {ty}` on line {line}, or pass `{name}.copy()`")
            } else {
                format!("make a separate copy with `{name}.copy()` before starting the task")
            };

            let why =
                format!("`{name}` must go with the task but someone else still holds it; {hint}");
            self.wrong(Kind::Type, span, why);
            return false;
        }

        if self.was_sent(id, span) {
            return false;
        }
        self.send_binding(id, span);
        true
    }

    /// The layout of owned arguments, and the stored layout of each collection entry.
    pub fn task_data(&self, ty: &Type) -> bool {
        match ty {
            Type::Str
            | Type::Bytes
            | Type::None
            | Type::Bool
            | Type::Int
            | Type::Sized(_)
            | Type::Float => true,
            Type::Rust(_) => {
                self.has_rust_trait(ty, "'static") && self.has_rust_trait(ty, "std::marker::Send")
            }

            Type::List(t) | Type::Set(t) => self.task_item(t),
            Type::Dict(k, v) => self.task_item(k) && self.task_item(v),
            _ => false,
        }
    }

    /// A collection stores a mutable item by reference unless the entry itself says `own`.
    fn task_item(&self, ty: &Type) -> bool {
        match ty {
            Type::Own(inner) => match inner.as_ref() {
                Type::Class(name, _) => self.heads.get(&name.path).is_some_and(|h| {
                    h.params.iter().all(|p| {
                        !p.ty.can_change() && !p.ty.has_own_parts() && self.task_item(&p.ty)
                    })
                }),
                t => self.task_data(t),
            },

            Type::Tuple(parts) => parts.iter().all(|p| self.task_item(p)),
            Type::Maybe(inner) => self.task_item(inner),
            _ => !ty.can_change() && self.task_data(ty),
        }
    }
}
