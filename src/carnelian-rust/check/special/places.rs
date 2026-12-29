//! `with`, and what stands in brackets behind an object.

use crate::check::checker::Checker;
use crate::check::declarations::{BEFORE, BEGIN, ENTERED};
use crate::program::{Expr, ExprKind, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// What `with` does before its lines. `word` says whether somebody takes what `__enter__` gives.
    pub fn entered(
        &mut self,
        word: &str,
        held: &tree::Expr,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        let of = self.value_as(held, wanted);
        if of.ty == Type::Broken {
            return self.broken();
        }

        let is_there = |name: &str| self.method_of(&of.ty, name).is_some();
        if !is_there("__enter__") || !is_there("__exit__") {
            let message =
                format!("`with` calls `__enter__` and `__exit__`, and {} has not both", of.ty);
            let write = "def __exit__(mutable self):".to_owned();
            self.wrong_type(held.span, message, "say what it does in the end", write);
            return self.broken();
        }

        // The value that a name takes is the object itself, or what the call gives.
        let class = self.owner_of(&of.ty, "__enter__");
        let gives_itself = self.entering.get(&class).copied();
        match (word, gives_itself) {
            (ENTERED, Some(_)) => return (of.kind, of.ty),
            (BEFORE, None) | (BEFORE | BEGIN, Some(true)) => return (ExprKind::Unit, Type::None),
            _ => {}
        }

        match self.special(&of, "__enter__", Vec::new(), held.span) {
            Some(one) => (one.kind, one.ty),
            None => self.broken(),
        }
    }

    /// Whether `with` can end with a value of this type.
    pub fn has_exit(&self, ty: &Type) -> bool {
        self.method_of(ty, "__exit__").is_some()
    }

    /// `of[at]`, where a class says what that is.
    pub fn special_item(&mut self, of: &Expr, at: &tree::Expr, span: Span) -> Option<Expr> {
        let head = self.method_of(&of.ty, "__getitem__")?;
        let wanted = head.params.first().map(|one| one.ty.clone());
        let at = self.value_as(at, wanted.as_ref());
        self.special(of, "__getitem__", vec![at], span)
    }

    /// `of[at] = value`, where a class says what that does. Gives nothing for everything else.
    pub fn put_item(&mut self, place: &tree::Expr, value: &tree::Expr) -> Option<Vec<StmtKind>> {
        let tree::ExprKind::Index { of, at } = &place.kind else {
            return None;
        };
        let is_there = |name: &String| ["__getitem__", "__setitem__"].contains(&name.as_str());
        if !self.methods.keys().any(|(_, name)| is_there(name)) {
            return None;
        }

        // Only one that has the method is looked at here.
        let (found, state) = (self.found.len(), self.state.clone());
        let of = self.value(of);
        let has_items = self.method_of(&of.ty, "__getitem__").is_some();
        let Some(head) = self.method_of(&of.ty, "__setitem__") else {
            if has_items {
                self.value(value);
                let message = format!("{} gives its items, and does not say how one is set", of.ty);
                let write = "def __setitem__(mutable self, at: ..., value: ...):".to_owned();
                self.wrong_type(place.span, message, "say it there", write);
                return Some(Vec::new());
            }

            self.found.truncate(found);
            self.state = state;
            return None;
        };

        let mut types = head.params.iter().map(|one| one.ty.clone());
        let (first, second) = (types.next(), types.next());
        let value = self.value_as(value, second.as_ref());
        let at = self.value_as(at, first.as_ref());
        if value.does_something() && at.does_something() {
            let message = "both of these do something, and Python begins on the right".to_owned();
            self.wrong_type(at.span, message, "work one out before", "at = ...".to_owned());
        }

        let one = self.special(&of, "__setitem__", vec![at, value], place.span)?;
        Some(vec![StmtKind::Value(one)])
    }

    /// The value as text, where a class says how it is written. `is_part` says whether it stands in
    /// something else, as in Python.
    pub fn as_text(&mut self, value: Expr) -> Expr {
        let span = value.span;
        for name in ["__str__", "__repr__"] {
            if let Some(one) = self.special(&value, name, Vec::new(), span) {
                return one;
            }
        }
        value
    }

    /// Checks that a method which only the language calls raises nothing, since no line says what happens
    /// then.
    pub fn raises_nothing(&mut self, method: &tree::Function) {
        let name = method.name.text.as_str();
        let may = ["__init__", "__call__"].contains(&name);
        if let (false, true, Some(first)) = (may, name.starts_with("__"), method.raises.first()) {
            let message =
                format!("the language calls `{name}`, and no line says what happens if it fails");
            let write = "or stop".to_owned();
            self.wrong_type(first.span, message, "end the program there", write);
        }
    }

    /// Notes whether an `__enter__` gives the object itself, and whether that is all it does.
    pub fn enters(&mut self, of: &str, methods: &[tree::Function]) {
        let one = methods.iter().find(|one| one.gives_itself);
        if let Some(one) = one {
            self.entering.insert(of.to_owned(), one.body.len() == 1);
        }
    }

    /// Checks that nothing is changed in a field of any of several, which only shows it.
    pub fn is_not_shown_only(&mut self, place: &Expr, span: Span) {
        let mut here = place;
        while let Some(of) = here.part_of() {
            if let (ExprKind::Field { name, .. }, Type::Any(..)) = (&here.kind, of.ty.bare()) {
                let message =
                    format!("`{name}` is only looked at here, since {} is any of several", of.ty);
                let write = format!("def set_{name}(mutable self, {name}: {}):", here.ty);
                return self.wrong_type(span, message, "change it in a method", write);
            }
            here = of;
        }
    }
}
