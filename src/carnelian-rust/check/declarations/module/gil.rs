//! The Python calls whose data must stay under the interpreter lock.

use std::collections::{HashMap, HashSet};

use crate::check::checker::Checker;
use crate::check::statements::every_value;
use crate::program::{ExprKind, Function, Program, Stmt, StmtKind};
use crate::source::Span;
use crate::types::Type;

/// A function and the class it belongs to, if any.
type Key = (Option<String>, String);

impl Checker {
    /// Keep shared handles under the GIL, including in helpers called by an export.
    pub(super) fn python_threads(&mut self, program: &mut Program) {
        if !self.by_steps || self.pythons.is_empty() {
            return;
        }

        for class in program.classes.iter().filter(|one| one.is_python && !one.is_error) {
            program.copies_deeply = true;
            if class.releases == Some(true) {
                self.needs_gil(&class.name, class.span);
            }

            for field in &class.fields {
                if let Some(bad) = self.unprotected(&field.ty) {
                    let message = format!(
                        "`{}.{}` holds {bad}, which Python cannot share between threads",
                        class.name, field.name
                    );
                    self.wrong_type(
                        field.span.unwrap_or(class.span),
                        message,
                        "keep ordinary data",
                        "str, int or a list".to_owned(),
                    );
                }
            }
        }

        let (locked, opaque) = protected(program);
        for function in program.functions.iter_mut().filter(|one| one.is_python) {
            let key = (None, function.name.clone());
            if locked.contains(&key) || function.releases.is_none() && opaque.contains(&key) {
                if function.releases == Some(true) {
                    self.needs_gil(&function.name, function.span);
                }
                function.releases = Some(false);
            }
        }
    }

    /// The repair for an explicit request to release the GIL around shared data.
    fn needs_gil(&mut self, name: &str, span: Span) {
        let message = format!("`{name}` uses a shared object and needs Python's GIL");
        self.wrong_type(
            span,
            message,
            "omit `release_gil=True`",
            format!("export {name} to python"),
        );
    }

    /// Find a field with thread affinity, even inside a private or recursive type.
    fn unprotected(&self, ty: &Type) -> Option<Type> {
        let mut seen = HashSet::new();
        let mut pending = vec![ty.clone()];
        while let Some(one) = pending.pop() {
            if !seen.insert(one.clone()) {
                continue;
            }

            match &one {
                Type::Class(name, _) => {
                    let Some(head) = self.heads.get(name) else { return Some(one) };
                    pending.extend(head.params.iter().map(|field| self.inside(&one, &field.ty)));
                }
                Type::Enum(info) => {
                    let Some(variants) = self.variants.get(&info.name) else { return Some(one) };
                    pending.extend(
                        variants.iter().flat_map(|(_, h)| h.params.iter().map(|p| p.ty.clone())),
                    );
                }

                Type::List(item) | Type::Set(item) | Type::Maybe(item) => {
                    pending.push((**item).clone())
                }
                Type::Dict(key, value) => pending.extend([(**key).clone(), (**value).clone()]),
                Type::Tuple(items) => pending.extend(items.iter().cloned()),
                Type::Rust(_) | Type::Any(..) | Type::Function(_) | Type::Param(_) => {
                    return Some(one)
                }
                _ => {}
            }
        }
        None
    }
}

/// Propagate the need for the GIL from callees to callers.
fn protected(program: &Program) -> (HashSet<Key>, HashSet<Key>) {
    let mut calls = HashMap::new();
    let (mut locked, mut opaque) = (HashSet::new(), HashSet::new());

    for (one, owner) in program.all_functions() {
        let key = (owner.map(str::to_owned), one.name.clone());
        let mut callees = Vec::new();
        if holds_handle(one, &mut callees) {
            locked.insert(key.clone());
        }
        if has_rust(&one.body) {
            opaque.insert(key.clone());
        }
        calls.insert(key, callees);
    }

    loop {
        let before = (locked.len(), opaque.len());
        for (caller, callees) in &calls {
            if callees.iter().any(|key| !calls.contains_key(key) || opaque.contains(key)) {
                opaque.insert(caller.clone());
            }

            if callees.iter().any(|key| locked.contains(key)) {
                locked.insert(caller.clone());
            }
        }
        if before == (locked.len(), opaque.len()) {
            return (locked, opaque);
        }
    }
}

/// Whether the compiler cannot inspect a block because it contains handwritten Rust.
fn has_rust(lines: &[Stmt]) -> bool {
    lines.iter().any(|line| {
        matches!(line.kind, StmtKind::Rust(_)) || line.blocks().into_iter().any(has_rust)
    })
}

/// Whether the signature or the body touches a handle that may also live in Python.
fn holds_handle(one: &Function, calls: &mut Vec<Key>) -> bool {
    let handle = |ty: &Type| matches!(ty, Type::Class(..) | Type::Enum(_) | Type::Any(..));
    if one.gives.has(&handle) || one.params.iter().any(|p| p.ty.has(&handle)) {
        return true;
    }

    let mut protected = !one.decorators.is_empty();
    let defaults = one.params.iter().filter_map(|p| p.default.as_ref().map(|d| &d.value));
    for value in every_value(&one.body).into_iter().chain(defaults) {
        value.walk(&mut |value| {
            protected |= value.ty.has(&handle);

            match &value.kind {
                ExprKind::Call { function, .. } => calls.push((None, function.clone())),
                ExprKind::CallMethod { class, name, .. } => {
                    calls.push((Some(class.clone()), name.clone()))
                }
                ExprKind::CallStatic(call) => {
                    calls.push((Some(call.class.clone()), call.name.clone()))
                }

                ExprKind::Const(_) | ExprKind::ClassConst { .. } => {
                    protected |= value.ty.has(&has_pointer);
                }
                ExprKind::CallValue { .. } | ExprKind::Closure(_) => protected = true,
                _ => {}
            }
        });
    }
    protected
}

/// Types whose constants can keep a handle alive between calls.
fn has_pointer(ty: &Type) -> bool {
    matches!(ty, Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Rust(_) | Type::Function(_))
}
