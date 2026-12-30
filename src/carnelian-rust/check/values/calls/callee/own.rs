//! Calls of functions, classes and methods of the program.

use crate::check::checker::{Checker, Head};
use crate::check::crates::Written;
use crate::check::declarations::{Choice, INIT};
use crate::check::values::calls::Given;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Mode, RustName, VarId};
use crate::syntax::tree;
use crate::syntax::write_value;
use crate::types::{said, short, Type};

impl Checker {
    /// A call of a function or a class of this module.
    pub fn call_of(
        &mut self,
        name: &str,
        head: &Head,
        choice: Choice,
        args: &[tree::Arg],

        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        // What no argument tells has to be written in Rust, too.
        let is_said = !choice.is_written && says_all(head, &choice);
        let is_raising = std::mem::take(&mut self.is_raising);
        if head.is_error && !is_raising {
            let message = format!("a `{}` can only be made to be raised", short(name));
            self.wrong(Kind::Type, call.span, message);
        }

        if head.is_async && short(name) == "main" {
            let why = "`main` starts the runtime and cannot be called here".to_owned();
            self.wrong_type(call.span, why, "move its body to", "async def run():".to_owned());
            return self.broken();
        }
        self.is_there_for(name, head, call.span);

        // A class with an `__init__` is made by that.
        let is_made = !head.is_class && self.classes.contains(name);
        let key = match is_made {
            true => (Some(name.to_owned()), INIT.to_owned()),
            false => (None, name.to_owned()),
        };
        let said = if is_made { (None, name.to_owned()) } else { key.clone() };
        let (lent, gives_own) = (self.lent_by(head).map(Box::new), head.gives_own.clone());
        let Given { args, left_out, waiting, head, types } =
            self.arguments(&said, head, choice, args, call.span);
        let (name, head) = (name.to_owned(), &head);

        let kind = if head.is_class {
            self.gives_nothing_hidden(&name, head, &left_out, &args);
            ExprKind::Make { class: name, left_out, args }
        } else {
            let all: Vec<&Expr> = args.iter().collect();
            self.call_effects(&key, &all, &head.gives, call.span);

            let (function, types, is_told, lent) = if is_made {
                (format!("{name}::new"), Vec::new(), true, None)
            } else {
                (name, types, is_said, lent)
            };

            let is_async = head.is_async;
            ExprKind::Call { is_async, function, types, is_told, args, lent, gives_own }
        };

        self.called(kind, head, waiting, call)
    }

    /// `of.name(args)`, a method of the program. The program writes `of` as `written`.
    pub fn call_method(
        &mut self,
        (of, written): (Expr, &str),
        name: &str,
        head: &Head,

        how: Written,
    ) -> (ExprKind, Type) {
        let call = how.call;
        if head.is_async && matches!(of.ty, Type::Any(..)) {
            let message = format!("`{name}` needs a concrete receiver");
            self.wrong(Kind::Type, of.span, message);
            return self.broken();
        }

        let class = self.owner_of(&of.ty, name);
        let key = (Some(class.clone()), name.to_owned());
        if let Type::Class(_, types) = &of.ty {
            self.copies_receiver(&key, types);
        }
        let choice = match how.brackets {
            Some(at) => self.written_choice(name, head, at),
            None => Choice::new(head, how.wanted),
        };

        // What no argument tells has to be written in Rust, too.
        let is_said = !choice.is_written && says_all(head, &choice);
        let lent = self.lent_by(head).map(Box::new);
        let gives_own = head.gives_own.clone();
        let Given { args, waiting, head, types, .. } =
            self.arguments(&key, head, choice, how.args, call.span);
        let types = if is_said { Vec::new() } else { types };
        let head = &head;
        let changes = head.receiver == Some(Mode::Mutable);

        let mut object = of.clone();
        if changes && self.method_receiver(&of, &head.gives) {
            self.change_by_call(&key, &of, written, of.span);
            object.kind = ExprKind::Lend(Box::new(of.clone()));
        }
        let all: Vec<&Expr> = std::iter::once(&object).chain(&args).collect();
        self.call_effects(&key, &all, &head.gives, call.span);

        let (name, of) = (name.to_owned(), Box::new(of));
        let is_async = head.is_async;
        let kind = ExprKind::CallMethod {
            class,
            name,
            is_async,
            of,

            changes,
            types,
            args,
            lent,
            gives_own,
        };
        self.called(kind, head, waiting, call)
    }

    /// A call with what happens when it fails, and the variables that get their values before.
    pub fn called(
        &mut self,
        mut kind: ExprKind,
        head: &Head,
        waiting: Vec<(VarId, Expr)>,
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let (ty, span) = (head.gives.clone(), call.span);
        if head.is_async && !self.awaited(call) {
            return self.broken();
        }

        if !head.raises.is_empty() {
            let made = Expr { kind, ty: ty.clone(), span };
            (kind, _) = self.handled(made, &head.raises, &write_value(call));
        }

        // Arguments that were written in another order are worked out in that order.
        let call = waiting.into_iter().rev().fold(kind, |kind, (var, value)| {
            let body = Box::new(Expr { kind, ty: ty.clone(), span });
            ExprKind::Hold { var, value: Box::new(value), body }
        });
        (call, ty)
    }

    /// A method can use a fresh receiver while computing a result.
    pub fn method_receiver(&mut self, of: &Expr, gives: &Type) -> bool {
        if *gives == Type::None || !of.is_temporary() {
            return self.need_place(of);
        }

        let objects = self.nodes(of);
        let heap = &self.state.heap;
        let changed = heap.reach(&objects);
        let shared = heap
            .vars
            .iter()
            .chain(&heap.sources)
            .any(|vars| !heap.reach(vars).is_disjoint(&changed));

        if shared || !heap.caller.is_disjoint(&changed) || heap.is_doubled(&objects, &changed) {
            let message = "this temporary may share what the method changes".to_owned();
            self.wrong_type(of.span, message, "change a copy", "clone(...)".to_owned());
            return false;
        }
        true
    }

    /// Whether a value that is to be changed has a place. If not, that is said.
    pub fn need_place(&mut self, of: &Expr) -> bool {
        if of.is_place() || of.ty == Type::Broken {
            return of.is_place();
        }

        let mut root = of;
        while let Some(above) = root.part_of() {
            root = above;
        }

        if let ExprKind::ClassConst { of: class, name, .. } = &root.kind {
            let class = short(class);
            let message = format!("`{name}` belongs to `{class}` and never changes");
            let wrong = crate::diagnostics::Diagnostic::new(Kind::Type, of.span, message)
                .or("change one of your own", format!("own = clone({class}.{name})"))
                .or("give each object its own", format!("{name}: {} = ...", root.ty));
            self.found.push(wrong);
            return false;
        }

        if let ExprKind::Const(one) = &root.kind {
            let name = &one.name;
            let name = self
                .near
                .iter()
                .find_map(|(local, full)| (full == name).then_some(local.as_str()))
                .unwrap_or_else(|| said(name));

            let message = format!("`{name}` is a value of the whole file, and never changes");
            self.wrong_type(
                of.span,
                message,
                "change one of your own",
                format!("own = clone({name})"),
            );
            return false;
        }

        if let ExprKind::Rust(call) = &of.kind {
            if let RustName::Field(name) = &call.name {
                let message = format!("`{name}` belongs to a type of Rust, and is only read here");
                let write = format!("own = clone(...{name})");
                self.wrong_type(of.span, message, "change one of your own", write);
                return false;
            }
        }

        let message = "this has no name, so nobody would see the change".to_owned();
        self.wrong_type(of.span, message, "give it one first", "own = ...".to_owned());
        false
    }
}

/// Whether the arguments of a call say what all of its open types are.
fn says_all(head: &Head, choice: &Choice) -> bool {
    let mut names = choice.names.iter();
    names.all(|one| head.params.iter().any(|param| param.ty.is_open_in(std::slice::from_ref(one))))
}
