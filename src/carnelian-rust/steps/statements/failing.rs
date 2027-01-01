//! Errors: where they go, and what happens on the way.

use crate::program::{Cause, ErrorValue, Exit, Expr, ExprKind, Handler, Rescue, Spec, Try};
use crate::steps::values::{gives_own, lent_by};
use crate::steps::writer::Writer;
use crate::steps::{Caught, Does, Kind, Make, Slot, Step, Way};
use crate::types::Type;

impl Writer {
    /// A call and its error handler.
    pub fn rescued(&mut self, value: &Expr) -> Slot {
        let ExprKind::Handled { call, raises, how, exit } = &value.kind else {
            unreachable!("only a call has an error handler")
        };
        let (own, lent) = (gives_own(call), lent_by(call));

        let Some(call) = self.does(call) else {
            return self.misses("this call that may fail");
        };
        let into = self.slot(value.ty.clone());
        self.slots[into].lent_by = lent;
        let Some(own) = own else {
            self.tries(Some(into), call, raises, how, *exit);
            return into;
        };

        let own = self.own_slot(own);
        self.tries(Some(own), call, raises, how, *exit);
        self.holds(own, into);
        into
    }

    /// A call that may give one of `raises` instead, and what happens then.
    pub fn tries(
        &mut self,
        into: Option<Slot>,
        (does, args): (Does, Vec<Slot>),
        raises: &[String],

        how: &Rescue,
        exit: Exit,
    ) {
        let error = self.slot_of(Type::None, Kind::Error(raises.to_vec()), false);
        let failed = self.block(|writer| match how {
            Rescue::Pass => writer.leave(Way::Failed(exit), Some(error)),
            Rescue::Stop => writer.leave(Way::Stop, Some(error)),
            Rescue::Other(other) => {
                let other = writer.error(other, &Cause::Caught, Some(error));
                writer.leave(Way::Failed(exit), Some(other));
            }
        });
        self.push(Step::Try { into, does, args, error, failed });
    }

    /// Another stable name for an error, without losing the binding that checks for changes.
    pub(in crate::steps) fn note_error_name(&mut self, var: Slot, of: Slot) {
        for (caught, names) in &mut self.caught {
            if of == *caught || names.contains(&of) {
                names.push(var);
                return;
            }
        }
    }

    /// Whether a value is another name for the caught error at this exit.
    fn same_error(&self, made: Slot, caught: Slot) -> bool {
        made == caught
            || self
                .caught
                .last()
                .is_some_and(|(slot, names)| *slot == caught && names.contains(&made))
    }

    /// An error of the program, with the one that led to it.
    fn error(&mut self, error: &ErrorValue, cause: &Cause, caught: Option<Slot>) -> Slot {
        let made = self.error_slot(error);
        let ty = &error.value.ty;

        let source = match &error.value.kind {
            ExprKind::Known(of) | ExprKind::AsAny(of) => Some(of),
            _ => None,
        };
        if let (Cause::Caught, Some(of), Some(slot)) = (cause, source, caught) {
            if matches!(of.kind, ExprKind::Local(var) if self.same_error(var, slot)) {
                return made;
            }
        }

        let args = match cause {
            Cause::Caught if !matches!(ty, Type::Rust(_)) => {
                let Some(one) = caught.filter(|one| !self.same_error(made, *one)) else {
                    return made;
                };
                vec![made, one]
            }
            Cause::Given(value) => vec![made, self.error_slot(value)],
            Cause::Clear => vec![made],
            _ => return made,
        };

        self.call(Does::Because, args, ty.clone())
    }

    /// An error carrier takes ownership of a Rust payload, including one that cannot be cloned.
    pub fn as_error(&mut self, of: &Expr) -> (Does, Vec<Slot>) {
        let slot = self.value(of);
        let slot = if matches!(of.ty, Type::Rust(_)) { self.hands_over(slot) } else { slot };
        (Does::As, vec![slot])
    }

    /// An owned error, with the local name for a Rust value whose type has no class name.
    fn error_slot(&mut self, error: &ErrorValue) -> Slot {
        let ty = &error.value.ty;
        if !matches!(ty, Type::Rust(_)) {
            return self.value(&error.value);
        }

        let slot = match &error.value.kind {
            ExprKind::Known(source) if source.ty.error_family().is_some() => {
                let root = self.value(source);
                self.call(Does::As, vec![root], ty.clone())
            }
            _ => {
                let made = self.value(&error.value);
                self.hands_over(made)
            }
        };
        self.slots[slot].kind = Kind::Error(vec![error.name.clone()]);
        slot
    }

    /// `raise error`.
    pub fn raises(&mut self, error: &ErrorValue, cause: &Cause, exit: Exit) {
        let raised = self.error(error, cause, self.caught.last().map(|(slot, _)| *slot));
        self.leave(Way::Failed(exit), Some(raised));
    }

    /// The two sides of a fallback write the same result, as in a `try` with one `except`. A line by itself has none.
    pub fn fallback(&mut self, value: &Expr, into: Option<Slot>) {
        let ExprKind::Fallback { number, yes, no, errors, concrete } = &value.kind else {
            unreachable!("only a fallback has an alternative after failure")
        };
        let arm = |writer: &mut Self, one: &Expr| match into {
            Some(into) => writer.value_into(into, one),
            None => writer.done(one),
        };

        let body = self.block(|writer| arm(writer, yes));
        let error = self.slot_of(Type::None, Kind::Error(errors.clone()), false);
        let other = self.block(|writer| arm(writer, no));
        let handler = Caught {
            fallback: value.ty != Type::None,
            errors: errors.clone(),
            concrete: concrete.clone(),
            into: error,
            body: other,
        };
        self.push(Step::Catch { number: *number, body, handlers: vec![handler] });
    }

    /// `try`, with its `except` inside of its `finally`.
    pub fn tried(&mut self, one: &Try) {
        if one.finally.is_empty() {
            return self.catches(one);
        }

        let way = self.way();
        self.closing += 1;
        let body = self.block(|writer| writer.catches(one));
        self.closing -= 1;
        let closes = self.block(|writer| writer.lines(&one.finally));
        self.push(Step::Scope { way, body, closes });
    }

    /// The lines of a `try` and of each `except`.
    fn catches(&mut self, one: &Try) {
        if one.handlers.is_empty() {
            return self.lines(&one.body);
        }

        let body = self.block(|writer| writer.lines(&one.body));
        let handlers = one.handlers.iter().map(|handler| self.handler(handler)).collect();
        self.push(Step::Catch { number: one.number, body, handlers });
    }

    /// The lines of an `except`.
    fn handler(&mut self, handler: &Handler) -> Caught {
        let into = self.slot_of(Type::None, Kind::Error(handler.errors.clone()), false);

        let body = self.block(|writer| {
            let current = match handler.var {
                Some((var, true)) => {
                    let ty = writer.slots[var].ty.clone();
                    let error = writer.call(Does::As, vec![into], ty);
                    writer.name(var, error);
                    var
                }

                Some((var, false)) if matches!(writer.slots[var].ty, Type::Rust(_)) => {
                    writer.holds(into, var);
                    into
                }
                // What the program changes in its error goes on with it.
                Some((var, false)) => {
                    writer.name(var, into);
                    var
                }
                None => into,
            };

            writer.caught.push((current, Vec::new()));
            writer.lines(&handler.body);
            writer.caught.pop();
        });
        Caught {
            fallback: false,
            errors: handler.errors.clone(),
            concrete: handler.concrete.clone(),
            into,
            body,
        }
    }

    /// `assert condition, message`. Without a message it says what the program does, and the two values that were
    /// compared if it `shows_values`.
    pub fn asserts(&mut self, condition: &Expr, message: Option<&Expr>, shows_values: bool) {
        if matches!(condition.kind, ExprKind::Bool(false)) {
            let said = match message {
                Some(message) => self.value(message),
                None => self.says(condition, None),
            };
            return self.leave(Way::Stop, Some(said));
        }

        let (on, pair) = match shows_values {
            true => self.asks(condition),
            false => (self.value(condition), None),
        };

        let no = self.block(|writer| {
            let said = match message {
                Some(message) => writer.value(message),
                None => writer.says(condition, pair),
            };
            writer.leave(Way::Stop, Some(said));
        });
        self.push(Step::Choose { on, yes: Vec::new(), no });
    }

    /// Whether a condition holds, and the two values that it compares, if it does nothing else.
    fn asks(&mut self, condition: &Expr) -> (Slot, Option<[Slot; 2]>) {
        let (test, is_not) = match &condition.kind {
            ExprKind::Not(inner) => (&**inner, true),
            _ => (condition, false),
        };
        let compares = match &test.kind {
            ExprKind::Compare { .. } | ExprKind::Contains { .. } => true,
            ExprKind::CallMethod { name, .. } => name == "__eq__",
            _ => false,
        };

        let Some((does, args)) = compares.then(|| self.does(test)).flatten() else {
            return (self.value(condition), None);
        };
        let pair = match (&does, args.as_slice()) {
            // The program says the item first.
            (Does::Contains, [of, item]) => Some([*item, *of]),
            (_, [left, right]) => Some([*left, *right]),
            _ => None,
        };

        let mut on = self.call(does, args, Type::Bool);
        if is_not {
            on = self.call(Does::Not, vec![on], Type::Bool);
        }
        (on, pair)
    }

    /// What an `assert` without a message says.
    fn says(&mut self, condition: &Expr, pair: Option<[Slot; 2]>) -> Slot {
        let written = self.make(Make::Written(condition.span), Type::Str);
        let (mut pieces, mut args) =
            (vec![Ok("assert ".to_owned()), Err(Spec::default())], vec![written]);

        for (name, value) in
            ["\n  left = ", ", right = "].into_iter().zip(pair.into_iter().flatten())
        {
            pieces.push(Ok(name.to_owned()));
            pieces.push(Err(Spec { repr: true, ..Spec::default() }));
            args.push(value);
        }
        self.call(Does::Format(pieces), args, Type::Str)
    }
}
