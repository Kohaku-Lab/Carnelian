//! The first use that determines the type of an empty local collection.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// A collection's shape, and the first place that supplies its missing types.
pub struct Empty {
    ty: Type,
    chosen: Option<Span>,
    blocked: bool,
}

impl Checker {
    /// Supplies the type of a local empty literal on each pass through the function.
    pub fn empty_local(&mut self, name: &tree::Name, value: &tree::Expr) -> Option<Type> {
        if name.text.contains('.') {
            return None;
        }

        let (ty, kind, example) = match &value.kind {
            tree::ExprKind::List(items) if items.is_empty() => {
                (Type::List(Box::new(Type::Broken)), "list", "list[int] = []")
            }
            tree::ExprKind::Dict(items) if items.is_empty() => (
                Type::Dict(Box::new(Type::Broken), Box::new(Type::Broken)),
                "dict",
                "dict[str, int] = {}",
            ),

            tree::ExprKind::Call { callee, args }
                if args.is_empty()
                    && callee.name().and_then(|n| self.builtin_named(n)) == Some(Function::Set) =>
            {
                (Type::Set(Box::new(Type::Broken)), "set", "set[int] = set()")
            }
            _ => return None,
        };

        let entry =
            self.empty.entry(name.span.start).or_insert(Empty { ty, chosen: None, blocked: false });
        let ty = entry.ty.clone();
        if entry.chosen.is_none() {
            entry.blocked = false;
            let message = format!("nothing says what this {kind} holds");
            let write = format!("{}: {example}", name.text);
            self.wrong_type(value.span, message, "say it with the name", write);
        }
        Some(ty)
    }

    /// The declaration site of a local from the current function.
    fn local_site(&self, value: &Expr) -> Option<usize> {
        let ExprKind::Local(var) = value.kind else { return None };
        if self.sealed.is_some_and(|first| var < first) {
            return None;
        }
        Some(self.vars[var].site)
    }

    /// Whether the collection's element types are still unknown.
    pub fn awaits_type(&self, value: &Expr) -> bool {
        self.local_site(value)
            .and_then(|site| self.empty.get(&site))
            .is_some_and(|entry| entry.chosen.is_none())
    }

    /// Keeps the declaration error when an operation needs the element type before it is known.
    pub fn needs_items(&mut self, value: &Expr) {
        if let Some(entry) = self.local_site(value).and_then(|site| self.empty.get_mut(&site)) {
            entry.blocked = true;
        }
    }

    /// Notes a concrete type and asks to check the function with that type from the start.
    pub fn infer_collection(&mut self, value: &Expr, candidate: &Type, span: Span) {
        let Some(site) = self.local_site(value) else { return };
        let Some(entry) = self.empty.get_mut(&site) else { return };
        if entry.chosen.is_some() || entry.blocked || !entry.ty.takes(candidate) {
            return;
        }
        if candidate.has(&|ty| *ty == Type::Broken) {
            entry.blocked = true;
            return;
        }
        if candidate.has(&|ty| *ty == Type::None) {
            return;
        }

        entry.ty = candidate.clone();
        entry.chosen = Some(span);
        self.again = true;
    }

    /// The item supplied by the first insertion or extension.
    pub fn infer_method(&mut self, of: &Expr, method: Method, args: &[Expr], span: Span) {
        if !self.awaits_type(of) {
            return;
        }

        let candidate = match (method, args.last()) {
            (Method::Append | Method::Insert, Some(item)) => Type::List(Box::new(item.ty.clone())),
            (Method::Add, Some(item)) => Type::Set(Box::new(item.ty.clone())),
            (Method::Extend, Some(list)) => list.ty.clone(),
            (Method::Clear, _) => return,
            _ => return self.needs_items(of),
        };
        self.infer_collection(of, &candidate, span);
    }

    /// The first assignment to an entry in an empty dictionary.
    pub fn first_entry(&mut self, place: &tree::Expr, value: &tree::Expr) -> bool {
        let tree::ExprKind::Index { of, at } = &place.kind else { return false };
        let Some(dict) = of.name().and_then(|name| self.place_of(name, false)) else {
            return false;
        };
        if !matches!(dict.ty, Type::Dict(..)) || !self.awaits_type(&dict) {
            return false;
        }

        let key = self.value(at);
        let value = self.value(value);
        let ty = Type::Dict(Box::new(key.ty), Box::new(value.ty));
        self.infer_collection(&dict, &ty, place.span);
        true
    }

    /// Adds the source of an inferred type to a later conflicting use.
    pub fn collection_origin(&mut self, of: &Expr, before: usize, from: usize) {
        if before == self.found.len() {
            return;
        }
        let Some(site) = self.local_site(of) else { return };
        let Some(entry) = self.empty.get(&site) else { return };

        let Some(first) = entry.chosen else { return };
        let line = self.own_source.place(first.start).line;
        for error in &mut self.found[before..] {
            if error.kind == Kind::Type && error.span.start >= from && error.span.start > first.end
            {
                error.message += &format!(" ({} inferred on line {line})", entry.ty);
            }
        }
    }
}
