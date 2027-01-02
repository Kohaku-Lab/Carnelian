//! A call of a function of a crate: its arguments, its types and its result.

use crate::check::checker::{Checker, Head};
use crate::check::crates::calls::{Called, Written};
use crate::check::crates::generics::{marked, unmarked};
use crate::check::crates::traits::{with_types, DEEP};
use crate::check::declarations::Choice;
use crate::check::values::Given;
use crate::diagnostics::{Diagnostic, Kind};
use crate::imports::{Callable, Receiver, Shape, Signature};
use crate::program::{Expr, ExprKind, RustCall, RustName};
use crate::source::Span;
use crate::syntax::{tree, write_value};
use crate::types::{Chosen, Foreign, Type};

impl Checker {
    /// A crate call, possibly with an input already checked to select its signature.
    pub(super) fn ordinary_call(
        &mut self,
        mut called: Called,
        signature: &Callable,
        written: Written,
        checked: Option<Expr>,
    ) -> (ExprKind, Type) {
        let (signature, head) = match self.call_head(&mut called, signature, written) {
            Ok(made) => made,
            Err(why) => {
                let message = format!("`{}` cannot be called from here: {why}", called.name);
                let wrong = Diagnostic::new(Kind::Type, written.call.span, message);
                self.found.push(wrong.or("call it in a function that is written in Rust", "rust:"));
                return self.not_called(written.args);
            }
        };

        let span = written.call.span;
        let mut choice = self.rust_choice(&called, &signature, &head, written);
        choice.input = checked.map(Box::new);
        let key = (None, called.name.to_owned());
        let given = self.arguments(&key, &head, choice, written.args, span);
        let Given { args, waiting, head: chosen, types, .. } = given;
        let mut known =
            unmarked(&head.generics.iter().map(|p| p.name.clone()).zip(types).collect());
        known.extend(called.known.clone());

        let takes = self.shapes_given(&signature, &known, &args, called.name, span);
        self.check_callbacks(&args, &takes, &known, &chosen.gives, span);
        let gives = with_types(&signature.gives, &known);
        self.check_snapshot(&gives, &chosen.gives, span);
        self.gives_no_part(&gives, &chosen.gives, called.name, span);
        let chosen = Head { gives: only_lent(&gives, &chosen.gives), ..chosen };
        self.keeps_no_hold(&signature, &chosen.gives, called.name, span);

        let (looks_into, temporary) = self.call_loans(&signature, &chosen.gives, &called, &args);
        let of = called.of.map(|of| self.receives(of, &signature, written.call));

        let mut kind = RustCall {
            name: self.qualified(called.path, &signature, &known),
            receiver: signature.receiver,
            of,
            args,
            takes,
            gives,
            raises: signature.raises.is_some(),
            types: said_types(&signature, &known),

            borrows: signature.borrowed_inputs(),
            looks_into,
            temporary,
            is_async: signature.is_async,
            must_use: signature.must_use.clone(),
        };

        self.check_effects(&kind, span, &chosen.gives);
        self.tuple_inputs(&chosen.gives, &signature, &mut kind);
        self.called(ExprKind::Rust(Box::new(kind)), &chosen, waiting, written.call)
    }

    /// The name of an associated function with its concrete receiver arguments.
    fn qualified(&self, name: RustName, signature: &Signature, known: &Chosen) -> RustName {
        match name {
            RustName::OfType(path, _, method) => {
                let args = self.args_said(&path, signature, known);
                RustName::OfType(path, args, method)
            }
            other => other,
        }
    }

    /// The signature and its checked head, including any concrete receiver arguments.
    fn call_head(
        &mut self,
        called: &mut Called,
        signature: &Callable,
        written: Written,
    ) -> Result<(Signature, Head), String> {
        let mut one = self.select_form(called, signature, written)?;
        self.project_inputs(&mut one, &mut called.known, written)?;
        self.resolve_bounds(&one.open, &mut called.known, DEEP)?;
        self.check_known_options(&one, &called.known, called.name, written.call.span);
        self.discard_borrowed_result(&mut one, written.call.span);
        let head = self.head_of(&one, &called.known)?;
        self.note_failure(&one, &called.known, written.call.span);
        Ok((one, head))
    }

    /// Any loans that can reach the next call or a new binding.
    fn call_loans(
        &self,
        sig: &Signature,
        ty: &Type,
        called: &Called,
        args: &[Expr],
    ) -> (Vec<crate::program::VarId>, Option<Span>) {
        let borrowed =
            sig.lends_itself || !sig.lends.is_empty() || ty.foreign_in(|one| one.borrows).is_some();
        if borrowed && (sig.raises.is_some() || !snapshot(sig, ty)) {
            self.looked_into(sig, called.of.as_ref(), args)
        } else {
            (Vec::new(), None)
        }
    }

    /// The open types inferred from explicit type arguments and the expected result.
    fn rust_choice(
        &mut self,
        called: &Called,
        signature: &Signature,
        head: &Head,
        written: Written,
    ) -> Choice {
        let equations = signature
            .open
            .iter()
            .filter(|one| !one.equalities.is_empty() && !called.known.contains_key(&one.name))
            .cloned()
            .collect();
        let Some(at) = written.brackets else {
            return Choice { equations, ..Choice::new(head, written.wanted) };
        };

        let is_said = |name: &str| {
            let own = signature.open.iter().find(|one| marked(&one.name) == name);
            own.is_some_and(|one| !is_told(signature, &one.name))
        };
        let said = head.generics.iter().filter(|one| is_said(&one.name)).cloned().collect();
        let choice = self.written_choice(called.name, &Head { generics: said, ..head.clone() }, at);

        let names = head.generics.iter().map(|one| one.name.clone()).collect();
        Choice { names, equations, ..choice }
    }

    /// The value that a method is called on, which it may change or use up.
    fn receives(&mut self, of: Expr, signature: &Signature, call: &tree::Expr) -> Expr {
        let (ty, span) = (of.ty.clone(), of.span);
        let kind = match signature.receiver {
            // A part of something was changed with the whole, and nobody can give it away.
            Some(Receiver::UsesUp) if gives_part(&of) => {
                let message = "this is a part of something else, and the call would use it up";
                let wrong = Diagnostic::new(Kind::Type, span, message);
                self.found.push(wrong.or("use it in a function that is written in Rust", "rust:"));
                return of;
            }
            Some(_) if gives_part(&of) => return of,

            // Something new may change on its way, when the line goes on with what comes of it.
            Some(Receiver::Changes) if is_new(&of) && signature.gives != Shape::Nothing => {
                ExprKind::Lend(Box::new(of))
            }

            Some(Receiver::Changes) if !ty.can_change() && ty.foreign().is_some() => {
                let message = format!("this {ty} is only lent, so nobody can change it here");
                let write = format!("own = clone({})", object_of(call));
                self.wrong_type(span, message, "change one of your own", write);
                return of;
            }

            Some(Receiver::Changes) if self.need_place(&of) => {
                self.change_receiver(&of, call.span.end);
                ExprKind::Lend(Box::new(of))
            }

            Some(Receiver::UsesUp) => {
                self.hands_on(&of, call.span.end);
                ExprKind::Give(Box::new(of))
            }
            _ => return of,
        };
        Expr { kind, ty, span }
    }

    /// Checks that nothing keeps hold of a value that the call changes. A part of it does not get so far.
    fn keeps_no_hold(&mut self, signature: &Signature, gives: &Type, name: &str, span: Span) {
        let is_held = signature.receiver == Some(Receiver::Changes) && signature.lends_itself;
        if !is_held
            || snapshot(signature, gives)
            || matches!(signature.gives, Shape::Type(..))
                && gives.foreign().is_some_and(|one| one.borrows && !one.is_clone)
            || signature.gives.is_part()
            || matches!(signature.gives, Shape::Iterator(_))
            || self.item_shape(gives).is_some()
        {
            return;
        }

        let message = format!("what `{name}` gives keeps hold of the value that it changes");
        let wrong = Diagnostic::new(Kind::Type, span, message);
        self.found.push(wrong.or("use it in a function that is written in Rust", "rust:"));
    }

    /// Checks that a call does not lend a part of a value that somebody may change later.
    fn gives_no_part(&mut self, gives: &Shape, ty: &Type, name: &str, span: Span) {
        let is_part = |one: &Shape| match one {
            Shape::Seen(item) => !matches!(**item, Shape::List(_)),
            _ => matches!(one, Shape::TypeRef(..)),
        };
        if gives.has(&is_part) && ty.can_change() && ty.foreign().is_none() {
            let message = format!("`{name}` gives a part of something that can change");
            let wrong = Diagnostic::new(Kind::Type, span, message);
            self.found.push(wrong.or("use it in a function that is written in Rust", "rust:"));
        }
    }

    /// Type arguments for an associated call that needs a default or an explicit type.
    fn args_said(&self, path: &str, signature: &Signature, known: &Chosen) -> Option<Vec<Type>> {
        let owner = self.type_at(path)?;
        if !owner.has_defaults && owner.open.iter().all(|name| is_told(signature, name)) {
            return None;
        }
        owner.open.iter().map(|name| known.get(name).cloned()).collect()
    }
}

/// The type of what a crate gives. A value that it only lends does not change, and one that nobody can copy
/// has to be there as long.
pub fn only_lent(gives: &Shape, ty: &Type) -> Type {
    let is_lent = match gives {
        Shape::Maybe(one) => matches!(**one, Shape::TypeRef(..) | Shape::Seen(_)),
        one => matches!(one, Shape::TypeRef(..) | Shape::Seen(_)),
    };
    let lent = |one: &Foreign| {
        let borrows = one.borrows || !one.is_clone;
        Type::Rust(Box::new(Foreign { can_change: false, borrows, ..one.clone() }))
    };

    match ty {
        Type::Rust(one) if is_lent => lent(one),
        Type::Maybe(inner) if is_lent => {
            only_lent(&Shape::Seen(Box::new(Shape::Bool)), inner).or_none()
        }
        ty => ty.clone(),
    }
}

/// Whether the call gives a reference that becomes a copy independent of the receiver.
fn snapshot(signature: &Signature, gives: &Type) -> bool {
    matches!(signature.gives, Shape::TypeRef(..))
        && gives.foreign().is_some_and(|ty| ty.is_clone && !ty.borrows)
}

/// Whether a value is a part of something, to be changed on this line.
fn gives_part(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::Rust(call) if call.gives_part())
}

/// Whether a crate made this value just now, for nobody else.
fn is_new(value: &Expr) -> bool {
    matches!(&value.kind, ExprKind::Rust(call) if matches!(call.gives, Shape::Type(..)) && !call.raises)
}

/// How the program writes the value that a method is called on.
fn object_of(call: &tree::Expr) -> String {
    let tree::ExprKind::Call { callee, .. } = &call.kind else { return String::new() };
    match &callee.kind {
        tree::ExprKind::Attribute { of, .. } => write_value(of),
        _ => write_value(callee),
    }
}

/// Whether an argument tells what an open type is.
fn is_told(signature: &Signature, name: &str) -> bool {
    let is_it = |one: &Shape| matches!(one, Shape::Open(of) | Shape::OpenRef(of) if of == name);
    signature.params.iter().any(|(_, s)| !matches!(s, Shape::Function(_)) && s.has(&is_it))
}

/// Explicit types for results and optional borrows whose payload Rust cannot infer.
fn said_types(signature: &Signature, known: &Chosen) -> Vec<Option<Type>> {
    let is_given = |name: &String| {
        let is_it = |one: &Shape| matches!(one, Shape::Open(of) | Shape::OpenRef(of) if of == name);
        let inferred = |(_, shape): &(String, Shape)| matches!(shape, Shape::Function(one) if one.gives.has(&is_it));
        let borrowed = |(_, arg): &(String, Shape)| matches!(arg, Shape::Maybe(inner) if matches!(&**inner, Shape::OpenRef(n) if n == name));
        (signature.gives.has(&is_it) || signature.params.iter().any(borrowed))
            && !signature.params.iter().any(inferred)
    };

    if !signature.generics.iter().any(is_given) {
        return Vec::new();
    }
    let said = signature.generics.iter().map(|name| known.get(name).filter(|_| is_given(name)));
    said.map(|ty| ty.cloned()).collect()
}
