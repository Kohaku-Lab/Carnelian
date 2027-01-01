//! What one function or constant does itself.

use crate::program::detaching::boundary::{is_container, is_object};
use crate::program::detaching::{long, Reason};
use crate::program::{Const, Expr, ExprKind, Function, Stmt, StmtKind};
use crate::source::Span;
use crate::types::Type;

/// The errors that are the same type wherever a function runs, or can be made so.
const KNOWN_ERRORS: [&str; 2] = ["IoError", "ParseError"];

/// A function of the file, or a constant with the class it belongs to.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Key {
    Call(String),
    Read(Option<String>, String),
}

impl Key {
    /// The name, as a message has it.
    pub fn name(&self) -> String {
        match self {
            Key::Call(name) | Key::Read(None, name) => name.clone(),
            Key::Read(Some(owner), name) => format!("{owner}.{name}"),
        }
    }
}

/// What stands in a body or in the value of a constant.
#[derive(Default)]
pub struct Found {
    /// The first thing that needs the GIL.
    pub reason: Option<Reason>,
    /// What it uses, each with the place where it does.
    pub uses: Vec<(Key, Span)>,
    pub has_pointers: bool,
    pub is_long: bool,
    pub fails: bool,
}

impl Found {
    /// Looks at the head and the lines of a function.
    pub fn function(one: &Function) -> Self {
        let mut found = Self { fails: !one.raises.is_empty(), ..Self::default() };
        let types = one.params.iter().map(|arg| &arg.ty).chain([&one.gives]);
        types.for_each(|ty| found.ty(ty, one.span));

        if !one.decorators.is_empty() {
            found.keep("has a decorator", one.span);
        }
        if one.is_async {
            found.keep("is `async`", one.span);
        }
        if one.generics.iter().any(|arg| !arg.traits.is_empty()) {
            found.keep("takes any type with a trait", one.span);
        }

        if let Some(error) = one.raises.iter().find(|e| !KNOWN_ERRORS.contains(&e.as_str())) {
            let error = error.trim_start_matches("crn::");
            found.keep(&format!("may raise `{error}`, which holds its cause"), one.span);
        }

        let defaults = one.params.iter().filter_map(|arg| arg.default.as_ref());
        defaults.for_each(|default| found.value(&default.value));
        found.lines(&one.body);
        one.vars.iter().for_each(|var| found.ty(&var.ty, one.span));
        found
    }

    /// Looks at the value of a constant.
    pub fn constant(one: &Const) -> Self {
        let mut found = Self::default();
        found.value(&one.value);
        if one.value.ty.has(&|ty| matches!(ty, Type::Rust(_))) {
            found.keep("reads a constant with a type of a crate", one.span);
        }
        found
    }

    /// Looks at lines and at the blocks below them.
    fn lines(&mut self, lines: &[Stmt]) {
        for line in lines {
            self.is_long |= long::is_long(line);
            if matches!(line.kind, StmtKind::Rust(_)) {
                self.keep("has lines of Rust", line.span);
            }

            line.values().into_iter().for_each(|value| self.value(value));
            line.blocks().into_iter().for_each(|block| self.lines(block));
        }
    }

    /// Looks at a value and everything in it.
    fn value(&mut self, value: &Expr) {
        value.walk(&mut |one| {
            self.ty(&one.ty, one.span);
            self.is_long |= long::is_slow(one);
            match &one.kind {
                ExprKind::Call { function, is_async, .. } => {
                    if *is_async {
                        self.keep("waits for a function that is `async`", one.span);
                    }
                    self.uses.push((Key::Call(function.clone()), one.span));
                }

                ExprKind::CallMethod { name, .. } => {
                    self.keep(&format!("calls the method `{name}`"), one.span)
                }
                ExprKind::CallStatic(call) => {
                    self.keep(&format!("calls `{}.{}`", call.class, call.name), one.span)
                }
                ExprKind::CallValue { .. } | ExprKind::Closure(_) => {
                    self.keep("uses a function as a value", one.span)
                }

                ExprKind::Const(of) if of.lazy => {
                    self.uses.push((Key::Read(None, of.name.clone()), one.span))
                }
                ExprKind::ClassConst { of, name, lazy: true, .. } => {
                    self.uses.push((Key::Read(Some(of.clone()), name.clone()), one.span))
                }
                _ => {}
            }
        });
    }

    /// Looks at a type that stands somewhere.
    fn ty(&mut self, ty: &Type, span: Span) {
        self.has_pointers |= ty.has(&is_container);
        if ty.has(&|ty| matches!(ty, Type::Function(_))) {
            self.keep("uses a function as a value", span);
        }
        if ty.has(&is_object) {
            self.keep("uses a shared object", span);
        }
        if ty.has(&|ty| matches!(ty, Type::Own(_))) {
            self.keep("uses a type with `own` in it", span);
        }
    }

    /// Notes what needs the GIL. The first one is enough.
    fn keep(&mut self, what: &str, span: Span) {
        self.reason.get_or_insert_with(|| Reason::new(what, span));
    }
}
