//! Concrete types for imported generic errors caught by a local handler.

use crate::check::checker::Checker;
use crate::imports::{Shape, Signature, IGNORED_ERROR};
use crate::source::Span;
use crate::types::{Chosen, Foreign, Type};

impl Checker {
    /// Only failures that reach a reader need a Rust error type.
    pub fn call_errors(&self, sig: &Signature, known: &Chosen) -> Result<Vec<String>, String> {
        let Some(path) = &sig.raises else { return Ok(Vec::new()) };
        let name = self.name_of(path);
        if self.ignores_error(&name) {
            return Ok(vec![IGNORED_ERROR.to_owned()]);
        }
        if path == IGNORED_ERROR {
            return Err("it fails with an error that is no type of a crate".to_owned());
        }

        self.is_an_error(path, sig, known)?;
        Ok(vec![name])
    }

    /// Whether this import names an error family with a concrete type supplied by a call.
    pub fn generic_error(&self, name: &str) -> bool {
        let Some(path) = self.taken_type(name) else { return false };
        let Some(ty) = self.type_at(path) else { return false };
        if ty.open.is_empty() || ty.lifetimes != 0 {
            return false;
        }

        self.all_apis().flat_map(|api| &api.impls).any(|rule| {
            rule.of == "std::error::Error"
                && matches!(&rule.target, Shape::Type(own, _) if own == path)
        })
    }

    /// The spelling used by calls, shared by aliases of one crate error.
    pub fn handler_name(&self, name: &str) -> String {
        self.taken_type(name).map_or_else(|| self.full(name), |path| self.name_of(path))
    }

    /// The nearest open handler of the error, not one of its namesakes in other blocks.
    pub fn catching_site(&self, name: &str) -> Option<usize> {
        self.tries.iter().rposition(|one| {
            one.is_open && (one.catches_all || one.catches.iter().any(|item| item == name))
        })
    }

    /// One handler can name an error without brackets if every call gives it the same type.
    pub fn note_failure(&mut self, sig: &Signature, known: &Chosen, span: Span) {
        if sig.error_args.is_empty() || !self.rescues.is_empty() {
            return;
        }
        let Some(path) = &sig.raises else { return };
        let name = self.name_of(path);
        if self.ignores_error(&name) {
            return;
        }
        let shape = Shape::Type(path.clone(), sig.error_args.clone());
        let Some(ty) = self.type_of_shape(&shape, known) else { return };

        self.reaching_error(name, ty, span);
    }

    /// The outer handler of a bare raise sees the same concrete payload as the inner one.
    pub fn forward_failure(&mut self, name: &str, span: Span) {
        let Some(one) = self.tries.last() else { return };
        if let Some((name, ty)) = one.concrete.iter().find(|(key, _)| key == name) {
            self.reaching_error(name.clone(), ty.clone(), span);
        }
    }

    /// Records a concrete failure arriving at a handler, rejecting conflicting instantiations.
    pub(in crate::check) fn reaching_error(&mut self, name: String, ty: Type, span: Span) {
        let Some(i) = self.catching_site(&name) else { return };
        let errors = &mut self.tries[i].concrete;

        let Some((_, earlier)) = errors.iter().find(|(key, _)| key == &name) else {
            errors.push((name, ty));
            return;
        };

        if earlier != &ty {
            let message = format!("`{name}` could be `{earlier}` or `{ty}` here");
            self.wrong_type(span, message, "use separate blocks for these calls", "try:".into());
        }
    }

    /// The error type bound to a single `except` variable.
    pub fn caught_type(&self, name: &str) -> Option<Type> {
        if let Some(path) = crate::types::builtins::error_path(name) {
            let error = Foreign { path: path.to_owned(), ..Foreign::default() };
            return Some(Type::Rust(Box::new(error)));
        }
        let alias = self.handler_name(name);
        let concrete = self.tries.last()?.concrete.iter().find(|(key, _)| key == &alias);
        if let Some((_, ty)) = concrete {
            return Some(ty.clone());
        }
        self.rust_type(self.taken_type(name)?, Vec::new())
    }
}
