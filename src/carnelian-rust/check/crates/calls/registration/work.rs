//! Direct async calls whose result a Rust consumer will wait for.

use std::collections::{BTreeMap, HashMap};

use crate::check::checker::{Checker, Head};
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, VarId};
use crate::source::Span;
use crate::types::{Foreign, Signature, Type};

/// The exact call being passed to Rust and the stream adapters still needing a future consumer.
#[derive(Default)]
pub struct Work {
    pub inner: Option<usize>,
    pub(super) spawned: Option<Span>,
    pub(super) upgraded: Option<Span>,
    pub(super) expected: Option<Span>,
    pub(super) pending: BTreeMap<usize, Span>,
    names: HashMap<VarId, usize>,
    /// The handle being awaited, by the launch expression that owns its inputs.
    pub(super) handles: HashMap<usize, (VarId, bool)>,
    pub(super) windows: HashMap<usize, usize>,
}

impl Work {
    /// Only the immediate argument or immediate body of a mapping lambda qualifies.
    pub fn accepts(&self, span: Span) -> bool {
        [self.expected, self.spawned, self.upgraded].contains(&Some(span))
    }

    /// The pending adapter, either in place or held by a name.
    pub(super) fn origin(&self, value: &Expr) -> Option<usize> {
        if let ExprKind::Local(id) = value.kind {
            self.names.get(&id).copied()
        } else {
            let id = value.span.end;
            (self.pending.contains_key(&id) || self.windows.contains_key(&id)).then_some(id)
        }
    }

    /// Which adapter a binding holds, including a transfer to another name.
    pub fn remember(&mut self, var: VarId, value: &Expr) {
        if let ExprKind::Rust(call) = &value.kind {
            if let (crate::program::RustName::Path(path), [task]) = (&call.name, &call.args[..]) {
                match path.as_str() {
                    "std::thread::spawn" | "tokio::task::spawn" | "tokio::spawn" => {
                        self.handles.insert(task.span.start, (var, path.starts_with("tokio::")));
                    }
                    _ => {}
                }
            }
        }

        if let Some(id) = self.origin(value) {
            if let ExprKind::Local(source) = value.kind {
                self.names.remove(&source);
            }
            self.names.insert(var, id);
        } else {
            self.names.remove(&var);
        }
    }
}

impl Checker {
    /// The success and failure of an async call belong to its future, not to its construction.
    pub fn work_output(&mut self, head: &Head, kind: &ExprKind, span: Span) -> Type {
        if self.work.spawned == Some(span) || self.work.upgraded == Some(span) {
            return self.retained_work(head, kind, span);
        }
        let direct = matches!(kind, ExprKind::Call { .. });
        let changes = head.params.iter().any(|p| p.mode != Mode::Read);

        let reason = if head.closes_on_cancel || !head.cleanup.is_empty() {
            Some("a cancelled job can stop without running its cleanup")
        } else if !direct || changes || head.raises.len() > 1 {
            Some("pass a named async function with read-only inputs and at most one error")
        } else if !self.stable_inputs(kind) {
            Some("give each job plain data or borrow a Rust object created before the mapper")
        } else if head.gives_own.is_some() || !head.generics.is_empty() {
            Some("use a concrete function with an ordinary result")
        } else {
            None
        };

        if let Some(why) = reason {
            self.wrong(Kind::Type, span, format!("await this call directly; {why}"));
            return Type::Broken;
        }

        Self::unpolled(head)
    }

    /// The Rust future with the call's output left inside it.
    pub(super) fn unpolled(head: &Head) -> Type {
        let output = Signature {
            takes: vec![],
            gives: head.gives.clone(),
            raises: head.raises.clone(),
            failure: head.raises.first().cloned(),
        };
        Type::Rust(Box::new(Foreign {
            path: "impl Future".into(),
            args: vec![Type::Function(Box::new(output))],
            ..Foreign::default()
        }))
    }

    /// Scalars and text snapshots are local; a borrowed Rust object must outlive the mapper.
    fn stable_inputs(&self, kind: &ExprKind) -> bool {
        let ExprKind::Call { args, .. } = kind else { return false };
        args.iter().all(|arg| match &arg.ty {
            Type::Int | Type::Bool | Type::Float | Type::Sized(_) | Type::Str | Type::Bytes => true,
            Type::Rust(data) if !data.borrows => {
                let ExprKind::Local(id) = arg.kind else { return false };
                self.sealed.is_some_and(|first| id < first) && !data.can_change
            }
            _ => false,
        })
    }

    /// Each stream of unpolled calls needs a consumer that requires futures.
    pub fn finish_work(&mut self) {
        for span in std::mem::take(&mut self.work.pending).into_values() {
            self.wrong_type(
                span,
                "this async call needs a stream consumer that waits for it".into(),
                "use",
                "requests.buffered(2)".into(),
            );
        }
    }
}
