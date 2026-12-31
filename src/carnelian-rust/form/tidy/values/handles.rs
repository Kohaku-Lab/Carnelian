//! A handle that is there to look through it once, without another one for that.

use std::collections::HashSet;

use crate::form::questions::Known;
use crate::form::rust::{Expr, Stmt, StmtKind};

/// The names of handles, while lines are gone through from the outside to the inside.
struct Handles<'a> {
    known: &'a Known,
    /// Names for what is in an optional handle, where a test found one.
    found: HashSet<String>,
}

/// `found.borrow()` for `found.clone().borrow()`, and the same for a method of its class.
pub fn handles(lines: &mut [Stmt], known: &Known) {
    Handles { known, found: HashSet::new() }.lines(lines);
}

impl Handles<'_> {
    /// The same for these lines and all below them.
    fn lines(&mut self, lines: &mut [Stmt]) {
        for line in lines {
            if let StmtKind::LetSome { name, value, .. } = &line.kind {
                self.test(name, value);
            }
            if let StmtKind::If { condition: Expr::IsSome { name, value }, .. }
            | StmtKind::While { condition: Some(Expr::IsSome { name, value }), .. } = &line.kind
            {
                self.test(name, value);
            }

            self.line(&mut line.kind);
            line.kind.blocks_mut().into_iter().for_each(|below| self.lines(below));
            line.kind.values_mut().into_iter().for_each(|value| self.inside(value));
        }
    }

    /// The same for the lines in a value.
    fn inside(&mut self, value: &mut Expr) {
        if let Some(lines) = value.lines_mut() {
            self.lines(lines);
        }
        value.all_parts_mut().into_iter().for_each(|part| self.inside(part));
    }

    /// Notes what a test for `Some(name)` finds.
    fn test(&mut self, name: &str, value: &Expr) {
        let of = match value {
            Expr::Method { on, name, .. } if name == "as_ref" => on,
            Expr::Borrow(of) => of,
            _ => return,
        };
        if matches!(&**of, Expr::Name(of) if self.known.optional_handles.contains(of)) {
            self.found.insert(name.to_owned());
        }
    }

    /// One line. What it opens is closed at its end, so it cannot give the name of a handle another one.
    fn line(&self, line: &mut StmtKind) {
        match line {
            StmtKind::Assign { place: Expr::Name(_), .. } => {}
            StmtKind::Assign { place: value, .. }
            | StmtKind::Let { value: Some(value), .. }
            | StmtKind::Value(value)
            | StmtKind::Return(Some(value)) => self.chain(value),
            _ => {}
        }
    }

    /// A chain that begins with `name.clone()`, where nothing on the way takes a variable. The name may stand
    /// for a part of that one.
    fn chain(&self, value: &mut Expr) {
        match value {
            Expr::Field { of: inner, .. } | Expr::Deref(inner) | Expr::Try(inner) => {
                self.chain(inner);
            }
            Expr::Method { on, name, args } if !args.iter().any(|arg| self.takes(arg)) => {
                self.called(on, name);
            }

            // The same in Rust that is written out: `on.method(args)`.
            Expr::Written(parts) => {
                let [Err(on), Ok(text), rest @ ..] = parts.as_mut_slice() else { return };
                let method = text.strip_prefix('.').and_then(|text| text.split('(').next());
                let Some(method) = method.filter(|_| text.ends_with('(')) else { return };
                if !rest.iter().filter_map(|one| one.as_ref().err()).any(|arg| self.takes(arg)) {
                    self.called(on, method);
                }
            }
            _ => {}
        }
    }

    /// What a method is called on.
    fn called(&self, on: &mut Expr, method: &str) {
        match self.handle(on, method) {
            Some(handle) => *on = handle,
            None => self.chain(on),
        }
    }

    /// The handle that a method can be called on as it is.
    fn handle(&self, on: &Expr, method: &str) -> Option<Expr> {
        let Expr::Method { on: handle, name: copies, .. } = on else { return None };
        let Expr::Name(name) = &**handle else { return None };

        let is_handle = self.known.handles.contains(name) || self.found.contains(name);
        let looks = matches!(method, "borrow" | "borrow_mut");
        let is_method = is_handle && !method.starts_with("into") && !method.starts_with("try_into");
        (copies == "clone" && (looks || is_method)).then(|| (**handle).clone())
    }

    /// Whether a value may take a variable away from its name.
    fn takes(&self, value: &Expr) -> bool {
        match value {
            Expr::Name(name) => {
                let is_number = name.starts_with(|one: char| one.is_ascii_digit());
                !is_number && !self.known.copied.contains(name)
            }

            Expr::Borrow(_) | Expr::Int(_) | Expr::Float(_) | Expr::Bool(_) | Expr::Text(_) => {
                false
            }
            Expr::Method { on, args, .. } if matches!(**on, Expr::Name(_)) => {
                args.iter().any(|arg| self.takes(arg))
            }

            Expr::Call { args, .. } => args.iter().any(|arg| self.takes(arg)),
            _ => true,
        }
    }
}
