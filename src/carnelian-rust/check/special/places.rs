//! `with`, and what stands in brackets behind an object.

use crate::check::checker::Checker;
use crate::check::crates::Written;
use crate::check::declarations::{BEFORE, BEGIN, ENTERED, GIVEN, LEFT, OPEN};
use crate::check::flow::Binding;
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Expr, ExprKind, Iteration, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// What one of the words means that stand for a part of a `with`.
    pub fn of_a_with(&mut self, word: &str, written: Written) -> (ExprKind, Type) {
        let (args, call) = (written.args, written.call);
        match (word, args) {
            (OPEN, _) => self.opened(written),
            (GIVEN, [value]) => {
                let value = self.value_as(&value.value, written.wanted);
                (value.kind, value.ty)
            }
            (LEFT, [held, said]) => self.left(&held.value, &said.value, call.span),
            (word, [held, ..]) => self.entered(word, &held.value, written.wanted),
            _ => self.broken(),
        }
    }

    /// A name in `with ... as ...` refers to the very slot that closes a Rust resource.
    pub fn name_entered(&mut self, name: &tree::Name, held: Expr) -> StmtKind {
        if ends_by_itself(&held.ty) && matches!(held.kind, ExprKind::Local(_)) {
            self.alias(name, held);
            return StmtKind::Pass;
        }

        let ty = self.initial_type(name, &held);
        self.let_name(name, None, ty, held)
    }

    /// A branch cannot change the name of the resource that the outer block closes.
    pub fn split_alias(&mut self, _before: &Binding, name: &tree::Name) -> StmtKind {
        let message = format!("`{}` names the resource of the outer `with`", name.text);
        self.wrong_type(name.span, message, "use another name", "other = ...".to_owned());
        StmtKind::Pass
    }

    /// What `with` does before its lines. `word` says whether somebody takes what `__enter__` gives.
    fn entered(
        &mut self,
        word: &str,
        held: &tree::Expr,
        wanted: Option<&Type>,
    ) -> (ExprKind, Type) {
        self.with_value = held.span;
        let of = self.value_as(held, wanted);
        if of.ty == Type::Broken {
            return self.broken();
        }

        if matches!(of.ty, Type::Iterator(_))
            || ends_by_itself(&of.ty) && self.method_of(&of.ty, "__exit__").is_none()
        {
            return match word {
                ENTERED => (of.kind, of.ty),
                _ => (ExprKind::Unit, Type::None),
            };
        }

        if !self.can_be_held(&of.ty, held.span) {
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

    /// Checks that a type says what `with` does before its lines and behind them.
    fn can_be_held(&mut self, ty: &Type, span: Span) -> bool {
        let is_there = |name: &str| self.method_of(ty, name).is_some();
        let enter = format!("def __enter__(mutable self) -> {ty}:");
        let missing = [
            ("__enter__", "say what it gives the lines", enter.as_str()),
            ("__exit__", "say what it does in the end", "def __exit__(mutable self):"),
        ];
        let missing = missing.into_iter().filter(|(name, ..)| !is_there(name));
        let missing: Vec<(&str, &str, &str)> = missing.collect();
        let (first, others) = match missing.as_slice() {
            [] => return true,
            [first, others @ ..] => (first.0, others),
        };

        // Only a class or an enum of the program can get one.
        if !matches!(ty, Type::Class(..) | Type::Enum(_)) {
            self.wrong(Kind::Type, span, format!("`with` ends something, and {ty} has no end"));
            return false;
        }
        let what = match others {
            [] => format!("no `{first}`"),
            _ => "neither of them".to_owned(),
        };

        let message = format!("`with` calls `__enter__` and `__exit__`, and {ty} has {what}");
        let wrong = Diagnostic::new(Kind::Type, span, message);
        let add =
            |wrong: Diagnostic, (_, means, write): &(&str, &str, &str)| wrong.or(*means, *write);
        self.found.push(missing.iter().fold(wrong, add));
        false
    }

    /// What runs at the end of a `with`: `__exit__`, or the end of an iterator or a Rust value.
    fn left(&mut self, held: &tree::Expr, said: &tree::Expr, span: Span) -> (ExprKind, Type) {
        let of = self.value(held);
        if matches!(of.ty, Type::Iterator(_)) {
            return self.iterating(Iteration::Close, vec![of], Type::None, span);
        }
        if let Some(head) = self.method_of(&of.ty, "__exit__") {
            return self.exit_call(of, head, span);
        }
        if !ends_by_itself(&of.ty) {
            // The line with the `with` said what is wrong.
            return self.broken();
        }

        self.handed_on.insert(of.span.start);
        let said = match &said.kind {
            tree::ExprKind::Text(said) => said,
            _ => "",
        };
        self.ended(of, said, span)
    }

    /// Checks what the `with` closed that is over at `end`, if `finally` are its last lines. The names for that
    /// mean nothing any more.
    pub fn closes(&mut self, finally: &[tree::Stmt], end: usize) {
        let Some((name, span)) = finally.iter().find_map(held_by) else {
            return;
        };
        let Some(place) = self.place_of(&name, false) else {
            return;
        };
        let Some(root) = place.root().filter(|_| ends_by_itself(&place.ty)) else {
            return;
        };
        if self.method_of(&place.ty, "__exit__").is_some() {
            return;
        }

        self.is_closed(&Expr { span, ..place }, root, end);
        let is_it = |binding: &Binding| binding.place.root() == Some(root);
        let names = self.names.values().filter(|one| is_it(one)).map(|one| one.name.clone());
        let names: Vec<String> = names.collect();
        for name in names {
            self.names.remove(&name);
            self.closed.insert(name);
        }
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
        let may = ["__init__", "__call__", "__exit__"].contains(&name);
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

    /// Checks for changes through read-only fields.
    pub fn is_not_shown_only(&mut self, place: &Expr, span: Span) {
        let mut here = place;
        while let Some(of) = here.part_of() {
            // A template keeps the original objects, not frozen copies.
            if !std::ptr::eq(place, here) && of.ty.template_item().is_some() {
                return;
            }
            if self.read_only_field(here, span) {
                return;
            }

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

/// Whether a value of this type closes what it stands for when it is gone, as a file does. There is only one
/// of it.
fn ends_by_itself(ty: &Type) -> bool {
    matches!(ty, Type::Rust(one) if !one.is_clone)
}

/// The name of what a line ends that stands behind the lines of a `with`, and where the program writes that.
fn held_by(line: &tree::Stmt) -> Option<(String, Span)> {
    let tree::StmtKind::Value(value) = &line.kind else {
        return None;
    };
    let value = match &value.kind {
        tree::ExprKind::Rescue { value, .. } => value,
        _ => value,
    };

    let tree::ExprKind::Call { callee, args } = &value.kind else {
        return None;
    };
    match (&callee.kind, args.as_slice()) {
        (tree::ExprKind::Name(word), [held, said]) if word == LEFT => match &held.value.kind {
            tree::ExprKind::Name(name) => Some((name.clone(), said.value.span)),
            _ => None,
        },
        _ => None,
    }
}
