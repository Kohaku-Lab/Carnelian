//! Rust tasks that take a direct async call or a one-shot callback returning one.

use crate::check::checker::{Checker, Head};
use crate::check::crates::calls::registration::streams::operation;
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::traits::shape_of;
use crate::diagnostics::Kind;
use crate::imports::{Bounds, CallKind, Closure, Shape};
use crate::program::{Expr, ExprKind, RustName};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Signature, Taken, Type};

/// The Rust handle to a running task.
const HANDLE: &str = "tokio::task::JoinHandle";
/// Axum's HTTP upgrade request.
const UPGRADE: &str = "axum::extract::ws::WebSocketUpgrade";

impl Checker {
    /// A real Tokio task or a WebSocket upgrade, selected by the imported declaration.
    pub(in crate::check::crates::calls::registration) fn task_call(
        &mut self,
        called: &Called,
        how: Written,
    ) -> Option<(ExprKind, Type)> {
        let before = self.found.len();
        let result = match &called.path {
            RustName::Path(name)
                if matches!(name.as_str(), "tokio::spawn" | "tokio::task::spawn") =>
            {
                self.spawn_call(called, how)
            }
            RustName::Method(name) if name == "on_upgrade" => {
                let receiver = called.of.as_ref()?.ty.foreign()?;
                if receiver.path != UPGRADE {
                    return None;
                }
                self.upgrade_call(called, how)
            }
            _ => return None,
        };

        Some(result.unwrap_or_else(|why| {
            if self.found.len() == before {
                self.wrong(Kind::Type, how.call.span, why);
            }
            self.broken()
        }))
    }

    /// Tokio owns the future and returns a handle to its output.
    fn spawn_call(
        &mut self,
        called: &Called,
        how: Written,
    ) -> Result<(ExprKind, Type), &'static str> {
        let why = "give spawn a direct async call, as in `spawn(work())`";
        let [arg] = how.args else { return Err(why) };
        if arg.name.is_some()
            || how.brackets.is_some()
            || !matches!(arg.value.kind, tree::ExprKind::Call { .. })
        {
            return Err(why);
        }
        let outer = self.work.spawned.replace(arg.value.span);
        let task = self.value(&arg.value);
        self.work.spawned = outer;
        let output = task.ty.work_output().ok_or(why)?;

        let ty =
            self.rust_type(HANDLE, vec![output.gives.clone()]).ok_or("missing Tokio JoinHandle")?;
        let mut call = operation(called.path.clone(), None, &ty);
        call.takes.push(shape_of(&task.ty));
        call.args.push(task);
        Ok((ExprKind::Rust(Box::new(call)), ty))
    }

    /// The callback owns its socket and all values carried from the route handler.
    fn upgrade_call(
        &mut self,
        called: &Called,
        how: Written,
    ) -> Result<(ExprKind, Type), &'static str> {
        let why = "pass an upgrade callback such as `lambda socket: serve(socket)`";
        let [arg] = how.args else { return Err(why) };
        let tree::ExprKind::Lambda(lambda) = &arg.value.kind else { return Err(why) };
        if arg.name.is_some() || how.brackets.is_some() {
            return Err(why);
        }
        let socket = self.rust_type("axum::extract::ws::WebSocket", vec![]).ok_or(why)?;
        let param = Taken { ty: socket.clone(), is_open: false, is_own: true };

        let guide = Type::Function(Box::new(Signature {
            takes: vec![param],
            gives: Type::None,
            raises: vec![],
            failure: None,
        }));

        let outer = self.work.upgraded.replace(lambda.value.span);
        let value = self.value_as(&arg.value, Some(&guide));
        self.work.upgraded = outer;
        let Type::Function(sig) = &value.ty else { return Err(why) };
        let output = sig.gives.work_output().ok_or(why)?;
        if output.gives != Type::None {
            return Err("an upgrade callback must finish without a result");
        }

        let body = self.rust_type("axum::body::Body", vec![]).ok_or(why)?;
        let ty = self.rust_type("axum::http::Response", vec![body]).ok_or(why)?;
        let mut call = operation(called.path.clone(), called.of.clone(), &ty);
        let bounds = Bounds { kind: CallKind::FnOnce, send: true, sync: false, is_static: true };

        let callback = Closure {
            bounds,
            takes: vec![shape_of(&socket)],
            gives: shape_of(&sig.gives),
            raises: None,
        };
        call.takes.push(Shape::Function(Box::new(callback)));
        call.args.push(value);
        self.check_thread_callbacks(&call.args, &call.takes);
        Ok((ExprKind::Rust(Box::new(call)), ty))
    }

    /// A local async function gives its captured owners to the task at the call site.
    pub fn local_handoff(&mut self, of: &Expr, kind: &mut ExprKind, written: usize, span: Span) {
        let Some(id) = of.root() else { return };
        if self.was_sent(id, span) {
            return;
        }
        let ExprKind::Call { args, .. } = kind else { return };
        let spawn = self.work.spawned == Some(span);

        for arg in &mut args[written..] {
            let mut source = &*arg;
            while let ExprKind::Lend(inner) | ExprKind::View(inner) = &source.kind {
                source = inner;
            }
            let Some(source) = source.root() else { continue };

            if self.was_sent(source, span) || !spawn {
                continue;
            }
            self.send_binding(source, span);
            arg.span = span;
            if matches!(&arg.ty, Type::Rust(_)) {
                arg.kind = ExprKind::Own(Box::new(arg.clone()));
            }
        }

        if spawn {
            self.send_binding(id, span);
        }
    }

    /// A handoff is final for the original binding, including on the next loop iteration.
    fn send_binding(&mut self, id: usize, span: Span) {
        let var = &self.vars[id];
        if self.loops.iter().any(|one| one.span.start > var.site) {
            let why =
                format!("`{}` would be given to a task again on the next iteration", var.name);
            self.wrong(Kind::Type, span, why);
        }
        self.state.sent.insert(id, span);
    }

    /// A read that would use a binding already owned by a running task.
    pub fn was_sent(&mut self, id: usize, span: Span) -> bool {
        let Some(sent) = self.state.sent.get(&id) else { return false };
        let line = self.own_source.place(sent.start).line;
        let name = &self.vars[id].name;
        let why = format!("`{name}` was given to a task on line {line}");
        self.wrong(Kind::Type, span, why);
        true
    }

    /// A retained task cannot erase an inner error or send thread-local handles.
    pub(in crate::check::crates::calls::registration) fn retained_work(
        &mut self,
        head: &Head,
        kind: &ExprKind,
        span: Span,
    ) -> Type {
        let spawn = self.work.spawned == Some(span);
        let reason = if !matches!(kind, ExprKind::Call { .. }) {
            Some("use an async function of the program")
        } else if !head.raises.is_empty() && spawn {
            Some("spawn would give two results: JoinError and the task's error; catch the task error inside the worker")
        } else if !head.raises.is_empty() {
            Some("handle errors inside the upgrade callback")
        } else if spawn && (head.closes_on_cancel || !head.cleanup.is_empty()) {
            Some("an aborted task cannot run this cleanup; await it directly")
        } else {
            None
        };

        if let Some(reason) = reason {
            self.wrong(Kind::Type, span, reason);
            return Type::Broken;
        }
        if !self.valid_task_inputs(head, kind, span) {
            return Type::Broken;
        }
        if let ExprKind::Call { function, .. } = kind {
            self.tasks.insert(function.clone());
        }
        Self::unpolled(head)
    }

    /// A sendable output and inputs that the worker owns until it finishes.
    fn valid_task_inputs(&mut self, head: &Head, kind: &ExprKind, span: Span) -> bool {
        let ExprKind::Call { args, .. } = kind else { return false };

        let transferable = |ty: &Type| match ty {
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
            _ => false,
        };

        let unsafe_input = args.iter().find(|arg| {
            let read = matches!(&arg.kind, ExprKind::Own(inner) if matches!(inner.kind, ExprKind::View(_)));
            !transferable(&arg.ty)
                || read && !self.has_rust_trait(&arg.ty, "std::marker::Sync")
                || matches!(arg.ty, Type::Rust(_))
                    && !matches!(arg.kind, ExprKind::Own(_) | ExprKind::Give(_))
        });
        let problem = unsafe_input
            .map(|a| &a.ty)
            .or_else(|| (!transferable(&head.gives)).then_some(&head.gives));

        if let Some(ty) = problem {
            let why = format!("`{ty}` cannot be sent to this task; pass owned Send data instead");
            self.wrong(Kind::Type, span, why);
            return false;
        }
        true
    }
}
