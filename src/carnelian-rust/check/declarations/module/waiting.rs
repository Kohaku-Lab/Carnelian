//! Checking where calls are awaited and which async functions can finish without recursion.

use std::collections::{BTreeMap, HashSet};

use crate::check::checker::Checker;
use crate::check::statements::every_value;
use crate::diagnostics::Kind;
use crate::program::{ExprKind, Function, Program};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::Type;

/// A function or method and its owner.
type Key = (Option<String>, String);

impl Checker {
    /// Checks the call or named Rust future following `await`, not its arguments.
    pub fn wait_for(
        &mut self,
        inner: &tree::Expr,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        if self.yields.is_some() {
            self.wrong(
                Kind::Type,
                span,
                "a producing function cannot await; move await to the consumer",
            );
            return self.broken();
        }

        if !self.may_wait() {
            let message = "`await` belongs in an async function".to_owned();
            self.wrong_type(span, message, "use", "async def".to_owned());
            return self.broken();
        }

        if matches!(inner.kind, tree::ExprKind::Name(_)) {
            return self.wait_on_name(inner, wanted);
        }
        if !matches!(inner.kind, tree::ExprKind::Call { .. }) {
            self.wrong_type(
                span,
                "`await` needs a call".to_owned(),
                "write",
                "await f()".to_owned(),
            );
            return self.broken();
        }

        let before = self.awaiting.replace(inner.span);
        let (kind, ty) = self.call(inner, wanted);
        let unused = std::mem::replace(&mut self.awaiting, before).is_some();
        if unused && ty != Type::Broken {
            self.wrong_type(
                span,
                "this call is not async".to_owned(),
                "remove `await`",
                write_value(inner),
            );
        }

        (kind, ty)
    }

    /// Whether the call that must be awaited has its own `await`.
    pub fn awaited(&mut self, call: &tree::Expr) -> bool {
        if self.awaiting == Some(call.span) {
            self.awaiting = None;
            return true;
        }

        let write = format!("await {}", write_value(call));
        let message = "this async call needs `await`".to_owned();
        let hint = if self.may_wait() { "wait for it" } else { "in an async def, use" };
        self.wrong_type(call.span, message, hint, write);
        false
    }

    /// Only the innermost function can give a wait its async context.
    fn may_wait(&self) -> bool {
        match self.callback_site {
            Some(site) => self.work.inner == Some(site),
            None => self.in_async && self.sealed.is_none(),
        }
    }

    /// Rejects async cycles and signatures that require a synchronous call.
    pub fn async_functions(&mut self, program: &Program) {
        let mut graph = BTreeMap::new();
        for (one, owner) in program.all_functions().filter(|(one, _)| one.is_async) {
            let name = &one.name;
            let why = if !one.decorators.is_empty() {
                Some("a decorator needs a synchronous function")
            } else if one.is_test {
                Some("a test function must be synchronous")
            } else if name.starts_with("__") && name.ends_with("__") {
                Some("a special method must be synchronous")
            } else {
                None
            };

            if let Some(why) = why {
                self.wrong_type(one.span, why.to_owned(), "use", format!("def {name}(...):"));
            }

            let key = (owner.map(str::to_owned), name.clone());
            graph.insert(key, (one.span, calls(one)));
        }

        self.suspended_tasks(program, &graph);
        let mut done = HashSet::new();

        for start in graph.keys() {
            if let Some(key) = cycle(&graph, start, &mut done, &mut HashSet::new()) {
                let message = format!("recursive `async def` (`{}`) is not supported yet", key.1);
                self.wrong_type(
                    graph[key].0,
                    message,
                    "rewrite as a loop",
                    "while ...:".to_owned(),
                );
            }
        }
    }
}

impl Checker {
    /// Values held across a wait in a task or an async function called from it.
    fn suspended_tasks(&mut self, program: &Program, graph: &BTreeMap<Key, (Span, Vec<Key>)>) {
        if self.tasks.is_empty() {
            return;
        }
        let mut seen = HashSet::new();
        let mut todo: Vec<_> = self.tasks.iter().map(|name| (None, name.clone())).collect();
        while let Some(key) = todo.pop() {
            if seen.insert(key.clone()) {
                if let Some((_, next)) = graph.get(&key) {
                    todo.extend(next.iter().cloned());
                }
            }
        }

        for (one, owner) in program.all_functions() {
            if !seen.contains(&(owner.map(str::to_owned), one.name.clone())) {
                continue;
            }
            self.task_locals(one);
        }
    }

    /// A thread-local binding used on both sides of a suspension.
    fn task_locals(&mut self, one: &Function) {
        let mut last = vec![0; one.vars.len()];
        let mut waits = Vec::new();

        for value in every_value(&one.body) {
            if value.waits() {
                waits.push(value.span.start);
            }
            value.walk(&mut |part| {
                if let ExprKind::Local(id) = part.kind {
                    last[id] = last[id].max(part.span.end);
                }
            });
        }

        for (var, end) in one.vars.iter().zip(last) {
            if !waits.iter().any(|&p| var.site < p && p < end) {
                continue;
            }
            let owns = matches!(var.role, crate::program::Role::Param(crate::program::Mode::Take));

            let travels = self.tasks.contains(&one.name)
                && matches!(var.role, crate::program::Role::Param(_))
                && matches!(var.ty, Type::List(_) | Type::Class(..));
            let safe = match &var.ty {
                t if travels => self.send_data(t),
                t if t.is_container() && (var.is_view || owns) => self.task_data(t),
                Type::Rust(_) => self.has_rust_trait(&var.ty, "std::marker::Send"),
                Type::Function(_) | Type::Iterator(_) | Type::Any(..) => false,
                ty => !ty.can_change(),
            };

            if !safe {
                let why = format!(
                    "`{}` cannot cross threads while this task waits; pass its data instead",
                    var.name
                );
                self.wrong(Kind::Type, one.span, why);
                break;
            }
        }
    }
}

/// Async calls in this function, including those inside a branch or a handler.
fn calls(one: &Function) -> Vec<Key> {
    let mut found = Vec::new();

    for value in every_value(&one.body) {
        value.walk(&mut |inner| match &inner.kind {
            ExprKind::Call { function, is_async: true, .. } => found.push((None, function.clone())),
            ExprKind::CallMethod { class, name, is_async: true, .. } => {
                found.push((Some(class.clone()), name.clone()));
            }
            ExprKind::CallStatic(call) if call.is_async => {
                found.push((Some(call.class.clone()), call.name.clone()));
            }
            _ => {}
        });
    }

    found
}

/// The first async function that reappears on this chain of calls.
fn cycle<'a>(
    graph: &'a BTreeMap<Key, (Span, Vec<Key>)>,
    key: &'a Key,
    done: &mut HashSet<&'a Key>,
    chain: &mut HashSet<&'a Key>,
) -> Option<&'a Key> {
    let (_, calls) = graph.get(key)?;
    if chain.contains(key) {
        return Some(key);
    }
    if !done.insert(key) {
        return None;
    }

    chain.insert(key);
    let found = calls.iter().find_map(|next| cycle(graph, next, done, chain));
    chain.remove(key);
    found
}
