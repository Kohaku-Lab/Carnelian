//! Calls: what one does, and the slots that it does it with.

use crate::program::{Expr, ExprKind, FileCall, Piece, RustCall, RustName, Spec};
use crate::steps::writer::{own_result, Writer};
use crate::steps::{Does, Slot, Step, Way};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// Argument positions whose parameters are open types.
fn open(args: &[Expr]) -> Vec<usize> {
    /// Whether the parameter of an argument has an open type, also where it is only lent.
    fn is_open(arg: &Expr) -> bool {
        match &arg.kind {
            ExprKind::Lend(inner) | ExprKind::View(inner) => is_open(inner),
            kind => matches!(kind, ExprKind::Open { .. }),
        }
    }
    args.iter().enumerate().filter(|(_, arg)| is_open(arg)).map(|(at, _)| at).collect()
}

/// The places of the arguments that a function only borrows. The first is at `from`.
fn viewed(args: &[Expr], from: usize) -> Vec<usize> {
    let is_view = |arg: &Expr| match &arg.kind {
        ExprKind::Lend(inner) => matches!(inner.kind, ExprKind::View(_)),
        kind => matches!(kind, ExprKind::View(_)),
    };
    args.iter().zip(from..).filter(|(arg, _)| is_view(arg)).map(|(_, at)| at).collect()
}

/// The places of the arguments that a function says it changes. The first is at `from`.
fn lent(args: &[Expr], from: usize) -> Vec<usize> {
    let args = args.iter().zip(from..);
    args.filter(|(arg, _)| matches!(arg.kind, ExprKind::Lend(_))).map(|(_, at)| at).collect()
}

/// What a call gives itself, with no pointer to it, if it does.
pub fn gives_own(value: &Expr) -> Option<Type> {
    let own = match &value.kind {
        ExprKind::Method { method: Method::Pop, of, .. } if of.ty.has_own_parts() => {
            return Some(value.ty.clone());
        }
        ExprKind::Call { gives_own, .. } | ExprKind::CallMethod { gives_own, .. } => gives_own,
        ExprKind::CallStatic(one) => &one.gives_own,
        _ => &None,
    };
    own_result(own)
}

impl Writer {
    /// What a call does, once everything that it needs is in a slot. `None` is for what is no call.
    pub fn does(&mut self, value: &Expr) -> Option<(Does, Vec<Slot>)> {
        self.of_program(value).or_else(|| self.of_language(value)).or_else(|| self.of_types(value))
    }

    /// Calls of functions, methods and classes.
    fn of_program(&mut self, value: &Expr) -> Option<(Does, Vec<Slot>)> {
        let (does, mut slots) = self.of_program_itself(value)?;

        // What is handed over goes last, when nobody here needs it any more.
        let first = usize::from(matches!(value.kind, ExprKind::CallMethod { .. }));
        for (at, arg) in handed(value).iter().enumerate() {
            if matches!(arg.kind, ExprKind::Own(_)) {
                slots[first + at] = self.hands_over(slots[first + at]);
            }
        }
        let args = slots;

        match waits(value) {
            true => Some((Does::Await(Box::new(does)), args)),
            false => Some((does, args)),
        }
    }

    /// The same without waiting for it.
    fn of_program_itself(&mut self, value: &Expr) -> Option<(Does, Vec<Slot>)> {
        Some(match &value.kind {
            ExprKind::Call { function, types, is_told, args, .. } => {
                let types = if *is_told { Vec::new() } else { types.clone() };
                let (open, changes, views) = (open(args), lent(args, 0), viewed(args, 0));
                let name = function.clone();
                let does = Does::Function { name, types, open, changes, views };
                (does, self.values(args))
            }

            ExprKind::CallMethod { class, name, of, types, args, changes, .. } => {
                let (class, name) = (class.clone(), name.clone());
                let (types, open) = (types.clone(), open(args));
                let changes = changes.then_some(0).into_iter().chain(lent(args, 1)).collect();
                let views = viewed(args, 1);
                let does = Does::Method { class, name, types, open, changes, views };
                (does, self.with(of, args))
            }

            ExprKind::CallStatic(one) => {
                let (class, name) = (one.class.clone(), one.name.clone());
                let (class_types, types) = (one.class_types.clone(), one.types.clone());
                let (open, changes) = (open(&one.args), lent(&one.args, 0));
                let views = viewed(&one.args, 0);
                let does = Does::Static { class, class_types, name, types, open, changes, views };
                (does, self.values(&one.args))
            }

            ExprKind::Make { class, left_out, args } => {
                let does = Does::New { class: class.clone(), left_out: left_out.clone() };
                (does, self.values(args))
            }
            ExprKind::CallValue { of, args } => (Does::Value, self.invoke(of, args)),
            ExprKind::Rust(one) => (Does::Crate(one.clone()), self.crate_inputs(one, &value.ty)),

            ExprKind::Builtin { function: Function::Hash, args } if matches!(&args[0].kind, ExprKind::CallMethod { name, .. } if name == "__hash__") => {
                (Does::HashOwn, self.values(args))
            }
            ExprKind::Builtin { function, args } => (Does::Builtin(*function), self.values(args)),
            ExprKind::Method { method, of, args } => self.method_call(*method, of, args),
            _ => return None,
        })
    }

    /// All arguments are ready before Rust takes ownership of the ones it cannot copy.
    fn crate_inputs(&mut self, call: &RustCall, result: &Type) -> Vec<Slot> {
        let values = call.values();
        let mut args: Vec<_> = values.iter().map(|value| self.value(value)).collect();
        if matches!(call.name, RustName::OfFile(FileCall::Drop | FileCall::Lines)) {
            return args;
        }

        let shapes = call.of.iter().map(|_| None).chain(call.takes.iter().map(Some));

        for ((slot, value), shape) in args.iter_mut().zip(values).zip(shapes) {
            if let Some(crate::imports::Shape::Function(wants)) = shape {
                if wants.bounds.is_static && matches!(value.kind, ExprKind::Closure(_)) {
                    self.slots[*slot].kind = crate::steps::Kind::Retained;
                    self.slots[*slot].is_own = true;
                }
            }

            if matches!(shape, Some(crate::imports::Shape::Open(_))) {
                continue;
            }

            if matches!(value.kind, ExprKind::Give(_) | ExprKind::Own(_))
                && matches!(&value.ty, Type::Rust(ty) if !ty.is_clone)
            {
                *slot = self.hands_over(*slot);
                continue;
            }

            if value.root().is_some_and(|root| call.looks_into.contains(&root))
                || shape.is_none()
                    && matches!(value.kind, ExprKind::Lend(_))
                    && matches!(
                        call.gives,
                        crate::imports::Shape::Type(..) | crate::imports::Shape::Iterator(_)
                    )
                    && result.foreign().is_some_and(|one| one.borrows)
            {
                *slot = self.loan(*slot, matches!(value.kind, ExprKind::Lend(_)));
            }
        }

        args
    }

    /// A guard for a shared source. Values such as text can be borrowed directly.
    fn loan(&mut self, slot: Slot, changes: bool) -> Slot {
        let kept = &self.slots[slot];
        if kept.is_view || !matches!(&kept.ty, Type::Rust(one) if !one.borrows) {
            return slot;
        }
        let loan = self.call(Does::Looks(changes), vec![slot], kept.ty.clone());
        self.slots[loan].is_view = true;
        loan
    }

    /// An update reads the other collection before changing what may be the same one.
    fn method_call(&mut self, method: Method, of: &Expr, args: &[Expr]) -> (Does, Vec<Slot>) {
        let mut slots = self.with(of, args);
        let updates = matches!(
            method,
            Method::Extend
                | Method::Update
                | Method::IntersectionUpdate
                | Method::DifferenceUpdate
                | Method::SymmetricDifferenceUpdate
        );

        if let [other] = args {
            if updates && of.ty == other.ty {
                slots[1] = self.call(Does::Part(Method::Copy), vec![slots[1]], other.ty.clone());
            }
        }
        (Does::Part(method), slots)
    }

    /// What the signs and the words of the language do.
    fn of_language(&mut self, value: &Expr) -> Option<(Does, Vec<Slot>)> {
        Some(match &value.kind {
            ExprKind::Negate(of) => (Does::Negate, vec![self.value(of)]),
            ExprKind::Not(of) => (Does::Not, vec![self.value(of)]),
            ExprKind::Truth(of) => (Does::Truth, vec![self.value(of)]),
            ExprKind::Arithmetic { op, left, right } => {
                (Does::Compute(*op), self.as_written(left, right).to_vec())
            }
            ExprKind::Compare { op, left, right } => {
                (Does::Compare(*op), self.as_written(left, right).to_vec())
            }

            ExprKind::Join { left, right } => (Does::Join, self.as_written(left, right).to_vec()),
            ExprKind::Repeat { of, times } => (Does::Repeat, self.as_written(of, times).to_vec()),
            ExprKind::Contains { of, item } => (Does::Contains, self.as_written(of, item).to_vec()),
            ExprKind::Slice { of, from, to, step } => {
                let ends = [from, to, step];
                let mut args = vec![self.value(of)];
                args.extend(ends.into_iter().flatten().map(|end| self.value(end)));
                (Does::Slice { has: ends.map(Option::is_some) }, args)
            }

            ExprKind::Format(pieces) => self.formatted(pieces),
            _ => return None,
        })
    }

    /// Questions about a type, and values as another one.
    fn of_types(&mut self, value: &Expr) -> Option<(Does, Vec<Slot>)> {
        Some(match &value.kind {
            ExprKind::ToFloat(of)
            | ExprKind::Distinct(of)
            | ExprKind::Widened(of)
            | ExprKind::Narrowed(of)
            | ExprKind::AsAny(of) => (Does::As, vec![self.value(of)]),

            ExprKind::IsNone { of, is_not } => {
                (Does::IsNone { is_not: *is_not }, vec![self.value(of)])
            }
            ExprKind::IsVariant { of, variant } => {
                (Does::IsVariant(variant.clone()), vec![self.value(of)])
            }
            ExprKind::IsInstance { of, target } => {
                (Does::IsInstance(target.clone()), vec![self.value(of)])
            }
            _ => return None,
        })
    }

    /// What something is called on, and then the arguments.
    fn with(&mut self, of: &Expr, args: &[Expr]) -> Vec<Slot> {
        let mut slots = vec![self.value(of)];
        slots.extend(self.values(args));
        slots
    }

    /// `f"..."`.
    fn formatted(&mut self, pieces: &[Piece]) -> (Does, Vec<Slot>) {
        let acts =
            |piece: &Piece| matches!(piece, Piece::Value { value, .. } if value.may_act_or_stop());
        let last = pieces.iter().rposition(acts).unwrap_or_default();

        let mut args = Vec::new();
        let mut parts = Vec::new();
        for (at, piece) in pieces.iter().enumerate() {
            let (value, spec) = match piece {
                Piece::Text(text) => {
                    parts.push(Ok(text.clone()));
                    continue;
                }
                Piece::Value { value, spec } => (value, spec),
            };

            // Each one is a text before the next is worked out, which may change it.
            let one = self.value(value);
            let is_changed =
                at < last && !matches!(value.kind, ExprKind::Text(_) | ExprKind::Int(_));
            if is_changed {
                let does = Does::Format(vec![Err((**spec).clone())]);
                args.push(self.call(does, vec![one], Type::Str));
                parts.push(Err(Spec::default()));
            } else {
                args.push(one);
                parts.push(Err((**spec).clone()));
            }
        }
        (Does::Format(parts), args)
    }

    /// A value that nobody takes.
    pub fn done(&mut self, value: &Expr) {
        let is_call = value.ty == Type::None && !matches!(value.kind, ExprKind::Handled { .. });
        let call = if is_call { self.does(value) } else { None };

        match call {
            Some((does, args)) => self.push(Step::Call { into: None, does, args }),

            None if value.ty.foreign_in(|_| true).is_some() => {
                let way = self.way();
                let body = self.block(|writer| {
                    writer.value(value);
                    writer.leave(Way::Behind(way), None);
                });
                self.push(Step::Scope { way, body, closes: Vec::new() });
            }

            None => {
                self.value(value);
            }
        }
    }
}

/// The arguments of a call of a function of the program.
fn handed(value: &Expr) -> &[Expr] {
    match &value.kind {
        ExprKind::Call { args, .. } | ExprKind::CallMethod { args, .. } => args,
        ExprKind::CallStatic(one) => &one.args,
        _ => &[],
    }
}

/// Whether a call of a function of the program has to be waited for. That of a crate says so itself.
fn waits(value: &Expr) -> bool {
    match &value.kind {
        ExprKind::Call { is_async, .. } | ExprKind::CallMethod { is_async, .. } => *is_async,
        ExprKind::CallStatic(one) => one.is_async,
        _ => false,
    }
}
