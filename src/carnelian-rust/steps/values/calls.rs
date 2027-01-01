//! Calls: what one does, and the slots that it does it with.

use crate::program::{Expr, ExprKind, Piece, Spec};
use crate::steps::writer::Writer;
use crate::steps::{Does, Slot, Step, Way};
use crate::types::builtins::{Function, Method};
use crate::types::Type;

/// Argument positions whose parameters are open types.
pub(super) fn open(args: &[Expr]) -> Vec<usize> {
    /// Whether the parameter of an argument has an open type, also where it is only lent.
    fn is_open(arg: &Expr) -> bool {
        match &arg.kind {
            ExprKind::Lend(inner) | ExprKind::View(inner) => is_open(inner),
            kind => matches!(kind, ExprKind::Open { .. }),
        }
    }
    args.iter().enumerate().filter(|(_, arg)| is_open(arg)).map(|(at, _)| at).collect()
}

/// The places of the arguments that are only lent to a function. The first is at `from`.
pub(super) fn viewed(args: &[Expr], from: usize) -> Vec<usize> {
    let is_view = |arg: &Expr| match &arg.kind {
        ExprKind::Lend(inner) => matches!(inner.kind, ExprKind::View(_)),
        kind => matches!(kind, ExprKind::View(_)),
    };
    args.iter().zip(from..).filter(|(arg, _)| is_view(arg)).map(|(_, at)| at).collect()
}

/// The places of the arguments that a function says it changes. The first is at `from`.
pub(super) fn lent(args: &[Expr], from: usize) -> Vec<usize> {
    let args = args.iter().zip(from..);
    args.filter(|(arg, _)| matches!(arg.kind, ExprKind::Lend(_))).map(|(_, at)| at).collect()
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
                let source = slots[first + at];
                slots[first + at] = self.reader(source).unwrap_or_else(|| self.hands_over(source));
            }
        }

        match waits(value) {
            true if value.ty.work_output().is_some() => {
                let borrowed = handed(value).iter().enumerate().filter_map(|(at, arg)| {
                    let ExprKind::Own(inner) = &arg.kind else { return None };
                    match inner.kind {
                        ExprKind::View(_) => Some((at, false)),
                        ExprKind::Lend(_) => Some((at, true)),
                        _ => None,
                    }
                });

                let returned = value.returned_inputs();
                Some((Does::Deferred(Box::new(does), borrowed.collect(), returned), slots))
            }
            true => Some((Does::Await(Box::new(does)), slots)),
            false => Some((does, slots)),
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
                let mut views = viewed(args, 1);
                if of.ty.views_self() {
                    views.insert(0, 0);
                }

                let mut slots = self.with(of, args);
                let name = self.exit_arguments(name, &mut slots);
                let does = Does::Method { class, name, types, open, changes, views };
                (does, slots)
            }

            ExprKind::CallStatic(one) => self.of_static(one),
            ExprKind::ClassConst { of, name, lazy, by: Some(by) } if self.has_kinds(&by.ty) => {
                let does = Does::OfClass { class: of.clone(), name: name.clone(), lazy: *lazy };
                (does, vec![self.value(by)])
            }
            ExprKind::Make { class, left_out, args } => {
                let does = Does::New { class: class.clone(), left_out: left_out.clone() };
                (does, self.values(args))
            }
            ExprKind::Iterate(action, args) => (Does::Iterate(*action), self.values(args)),
            ExprKind::CallValue { of, args } => (Does::invoking(&of.ty), self.invoke(of, args)),
            ExprKind::Rust(one) => (Does::Crate(one.clone()), self.crate_inputs(one, &value.ty)),

            ExprKind::Builtin { function: Function::Hash, args } if matches!(&args[0].kind, ExprKind::CallMethod { name, .. } if name == "__hash__") => {
                (Does::HashOwn, self.values(args))
            }

            ExprKind::Builtin { function, args } if function.is_clone() => {
                (Does::Builtin(self.cloner(*function, &args[0].ty)), self.values(args))
            }
            ExprKind::Builtin { function, args } => (Does::Builtin(*function), self.values(args)),
            ExprKind::Method { method, of, args } => self.method_call(*method, of, args),
            _ => return None,
        })
    }

    /// An update reads the other collection before changing what may be the same one.
    fn method_call(&mut self, method: Method, of: &Expr, args: &[Expr]) -> (Does, Vec<Slot>) {
        let mut slots = self.with(of, args);

        // Things that stand right in a list go over to the other one.
        if method == Method::Extend && of.ty.has_own_parts() {
            slots[1] = self.hands_over(slots[1]);
            return (Does::Part(method), slots);
        }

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
            ExprKind::AsAny(of) if value.ty.error_family().is_some() => self.as_error(of),

            ExprKind::ToFloat(of)
            | ExprKind::Distinct(of)
            | ExprKind::Widened(of)
            | ExprKind::Narrowed(of)
            | ExprKind::Known(of)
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
        let acts = |piece: &Piece| match piece {
            Piece::Text(_) => false,
            Piece::Value { value, sizes, .. } => {
                value.may_act_or_stop() || sizes.iter().any(Expr::may_act_or_stop)
            }
        };
        let last = pieces.iter().rposition(acts).unwrap_or_default();

        let mut args = Vec::new();
        let mut parts = Vec::new();
        for (at, piece) in pieces.iter().enumerate() {
            let (value, spec, sizes) = match piece {
                Piece::Text(text) => {
                    parts.push(Ok(text.clone()));
                    continue;
                }
                Piece::Value { value, spec, sizes } => (value, spec, sizes),
            };

            // Each one is a text before the next is worked out, which may change it.
            let start = args.len();
            args.push(self.value(value));
            for (i, size) in sizes.iter().enumerate() {
                let slot = self.value(size);
                let does = Does::FormatSize { width: i == 0 && spec.takes_width };
                args.push(self.call(does, vec![slot], Type::Int));
            }

            if at < last && !matches!(value.kind, ExprKind::Text(_) | ExprKind::Int(_)) {
                let does = Does::Format(vec![Err((**spec).clone())]);
                let inputs = args.split_off(start);
                args.push(self.call(does, inputs, Type::Str));
                parts.push(Err(Spec::default()));
            } else {
                parts.push(Err((**spec).clone()));
            }
        }

        (Does::Format(parts), args)
    }

    /// A value that nobody takes.
    pub fn done(&mut self, value: &Expr) {
        if value.ty == Type::None && matches!(value.kind, ExprKind::Fallback { .. }) {
            return self.fallback(value, None);
        }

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
