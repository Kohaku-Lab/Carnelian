//! A computed attribute is a read, with no stable place behind it.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, MethodKind, Mode, Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;

impl Checker {
    /// The same promise holds on a declaration, a trait requirement and an implementation.
    pub(super) fn property_head(&mut self, method: &tree::Function) {
        if method.method_kind != MethodKind::Property {
            return;
        }
        let plain = method.receiver.as_ref().is_some_and(|r| !r.is_cls && r.mode == Mode::Read);
        let yields = method
            .gives
            .as_ref()
            .is_some_and(|ty| matches!(ty.form, tree::TypeForm::Iteration { yields: true, .. }));

        let reason = if !plain || !method.params.is_empty() || !method.generics.is_empty() {
            "takes only a read-only `self`"
        } else if method.is_async || yields || !method.raises.is_empty() {
            "cannot raise, await or yield"
        } else if method.gives.is_none() {
            "must return a value"
        } else {
            return;
        };
        self.bad_property(method.name.span, reason);
    }

    /// A property may compute intermediate values, but may not edit objects or suspend.
    pub(super) fn property_body(&mut self, method: &tree::Function, body: &[Stmt]) {
        if method.method_kind != MethodKind::Property {
            return;
        }
        if let Some(span) = forbidden(&method.body) {
            self.bad_property(span, "cannot raise, await or yield");
        } else if let Some(span) = mutation(body) {
            self.bad_property(span, "cannot change a value");
        }
    }

    /// A regular method advertises its work at the call site.
    fn bad_property(&mut self, span: Span, reason: &str) {
        self.wrong(
            Kind::Type,
            span,
            format!("a property {reason}; remove `@property` and use a regular method"),
        );
    }

    /// A property has no argument list, not even an empty one.
    pub fn called_property(
        &mut self,
        receiver: &str,
        name: &tree::Name,
        how: crate::check::crates::Written,
    ) -> (ExprKind, crate::types::Type) {
        let why = format!("`{}` is a property, not a method", name.text);
        let read = format!("{receiver}.{}", name.text);
        self.wrong_type(how.call.span, why, "remove the parentheses", read);
        self.broken()
    }

    /// A property reads its receiver exactly once using normal instance dispatch.
    pub fn read_property(
        &mut self,
        of: Expr,
        name: &tree::Name,
        head: &crate::check::checker::Head,
        whole: &tree::Expr,
    ) -> (ExprKind, crate::types::Type) {
        self.is_of_this_file(&of.ty, name);
        let how =
            crate::check::crates::Written { args: &[], brackets: None, wanted: None, call: whole };
        self.call_method((of, ""), &name.text, head, how)
    }

    /// Whether the target or an enclosing projection came from a property read.
    pub fn property_write(&mut self, place: &Expr) -> bool {
        let mut root = place;
        while let Some(parent) = root.part_of() {
            root = parent;
        }
        let ExprKind::CallMethod { of, name, .. } = &root.kind else { return false };
        let Some(head) = self.method_of(&of.ty, name) else { return false };
        if head.method_kind != MethodKind::Property {
            return false;
        }

        let why = format!("`{name}` is a read-only property; change the underlying field instead");
        self.wrong(Kind::Type, root.span, why);
        true
    }
}

/// Explicit error and suspension syntax belongs to the containing function only.
fn forbidden(lines: &[tree::Stmt]) -> Option<Span> {
    use tree::StmtKind as Line;
    for line in lines {
        match line.kind {
            Line::Function(_) => continue,
            Line::Raise { .. } | Line::Yield(_) => return Some(line.span),
            _ => {}
        }

        for value in line.values() {
            let mut found = None;
            value.walk(&mut |one| {
                use tree::{ExprKind as Value, Rescue};
                if matches!(
                    one.kind,
                    Value::Await(_) | Value::Rescue { how: Rescue::Pass | Rescue::Other(_), .. }
                ) {
                    found = Some(one.span);
                }
            });

            if found.is_some() {
                return found;
            }
        }

        if let Some(span) = line.blocks().into_iter().find_map(forbidden) {
            return Some(span);
        }
    }
    None
}

/// A store or a mutation required by any operation, even in a nested block.
fn mutation(body: &[Stmt]) -> Option<Span> {
    for line in body {
        match line.kind {
            StmtKind::Put { .. }
            | StmtKind::Delete(_)
            | StmtKind::Swap { .. }
            | StmtKind::Update { .. }
            | StmtKind::Rust(_)
            | StmtKind::Set { is_first: false, .. } => return Some(line.span),
            _ => {}
        }

        for value in line.values() {
            let mut change = None;
            value.walk(&mut |one| {
                // A fresh receiver is still changed even though it is not a place.
                if one.changed().is_some()
                    || matches!(one.kind, ExprKind::CallMethod { changes: true, .. })
                {
                    change = Some(one.span);
                }
            });

            if change.is_some() {
                return change;
            }
        }

        if let Some(span) = line.blocks().into_iter().find_map(mutation) {
            return Some(span);
        }
    }
    None
}
