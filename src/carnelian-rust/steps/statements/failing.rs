//! Errors: where they go, and what happens on the way.

use crate::program::{Exit, Expr, ExprKind, Handler, Rescue, Try};
use crate::steps::writer::Writer;
use crate::steps::{Caught, Does, Kind, Slot, Step, Way};
use crate::types::Type;

impl Writer {
    /// `call or raise`, `call or stop`, and what stands where a value would.
    pub fn rescued(&mut self, value: &Expr) -> Slot {
        match &value.kind {
            ExprKind::Handled { call, raises, how, exit } => {
                let Some(call) = self.does(call) else {
                    return self.misses("this call that may fail");
                };
                let into = self.slot(value.ty.clone());
                self.tries(Some(into), call, raises, how, *exit);
                into
            }

            ExprKind::Leave(how, exit) => {
                self.goes(how, None, *exit);
                self.slot(value.ty.clone())
            }
            _ => unreachable!("only these go away"),
        }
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
        let failed = self.block(|writer| writer.goes(how, Some(error), exit));
        self.push(Step::Try { into, does, args, error, failed });
    }

    /// Goes away where a value cannot be had.
    fn goes(&mut self, how: &Rescue, error: Option<Slot>, exit: Exit) {
        match how {
            Rescue::Pass => self.leave(Way::Failed(exit), error),
            Rescue::Stop => self.leave(Way::Stop, error),
            Rescue::Other(other) => {
                let other = self.error(other, error);
                self.leave(Way::Failed(exit), Some(other));
            }
        }
    }

    /// An error of the program, with the one that led to it.
    fn error(&mut self, error: &Expr, cause: Option<Slot>) -> Slot {
        let made = self.value(error);
        match cause {
            Some(cause) => self.call(Does::Because, vec![made, cause], error.ty.clone()),
            None => made,
        }
    }

    /// `raise error`.
    pub fn raises(&mut self, error: &Expr, has_cause: bool, exit: Exit) {
        let cause = self.caught.last().copied().filter(|_| has_cause);
        let error = self.error(error, cause);
        self.leave(Way::Failed(exit), Some(error));
    }

    /// `try`, with its `except` inside of its `finally`.
    pub fn tried(&mut self, one: &Try) {
        if one.finally.is_empty() {
            return self.catches(one);
        }

        let way = self.way();
        let body = self.block(|writer| writer.catches(one));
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
            writer.caught.push(into);
            match handler.var {
                Some((var, true)) => {
                    let ty = writer.slots[var].ty.clone();
                    let said = writer.call(Does::Says, vec![into], ty);
                    writer.name(var, said);
                }
                Some((var, false)) => writer.name(var, into),
                None => {}
            }

            writer.lines(&handler.body);
            writer.caught.pop();
        });
        Caught { errors: handler.errors.clone(), into, body }
    }

    /// `assert condition, message`.
    pub fn asserts(&mut self, condition: &Expr, message: Option<&Expr>, show_values: bool) {
        if show_values {
            self.misses("an `assert` that shows its values");
        }

        let on = self.value(condition);
        let no = self.block(|writer| {
            let said = message.map(|message| writer.value(message));
            writer.leave(Way::Stop, said);
        });
        self.push(Step::Choose { on, yes: Vec::new(), no });
    }
}
