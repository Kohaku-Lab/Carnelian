//! What happens when a value cannot be had.

use crate::check::INIT;
use crate::lower::declarations::Lowerer;
use crate::lower::errors::{case_name, full_name, PARSE};
use crate::lower::forms::{Expr, Helper};
use crate::program::{self, Exit, ExprKind, Rescue};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// A call that may fail, and what happens then.
    pub fn handled(
        &mut self,
        call: &program::Expr,
        raises: &[String],
        how: (&Rescue, Exit),
        span: Span,
    ) -> Expr {
        let made = match call.lends() {
            Some(_) => self.call_itself(call),
            None => self.plain(call),
        };
        self.settled(made, call, raises, how, span)
    }

    /// The value out of `made`, which is what `call` or one of its items gives.
    pub fn settled(
        &mut self,
        made: Expr,
        call: &program::Expr,
        raises: &[String],
        (how, exit): (&Rescue, Exit),
        span: Span,
    ) -> Expr {
        let is_near = !matches!(how, Rescue::Stop) && self.parses_elsewhere(call, raises);
        let is_simple = exit == Exit::Caller && !self.is_held();
        let gives = call.ty != Type::None;

        match how {
            Rescue::Stop => self.stop_call(made, call, raises, span),

            Rescue::Pass => {
                if exit == Exit::Caller && raises.len() > 1 {
                    if let Some(name) = self.error_source(call) {
                        self.converts(&name, raises);
                    }
                }

                match is_simple {
                    true => Expr::Try(Box::new(made)),
                    false => {
                        let ways = self.ways(call, raises, exit, is_near);
                        Expr::OrLeave { value: Box::new(made), gives, ways }
                    }
                }
            }

            // The first error is the cause of the other one.
            Rescue::Other(error) => {
                let cause = self.plan.free("cause");
                let given = Expr::Name(cause.clone());
                let is_near = is_near && raises.len() == 1;
                let because = vec![if is_near { own_parse_error(given) } else { given }];
                let other = self.plain(error).method("because", because);
                if is_simple {
                    let closure = Expr::Closure { params: vec![cause], value: Box::new(other) };
                    return Expr::Try(Box::new(made.method("map_err", vec![closure])));
                }

                let leaves = self.thrown_inside(other, class_of(error), exit, span);
                Expr::OrLeave { value: Box::new(made), gives, ways: vec![(cause, leaves)] }
            }
        }
    }

    /// A stop reports the Rust error, or the call name when the error carries no information.
    fn stop_call(
        &mut self,
        made: Expr,
        call: &program::Expr,
        raises: &[String],
        span: Span,
    ) -> Expr {
        let line = self.line(span);
        match &call.kind {
            ExprKind::Rust(one) if raises == [crate::imports::UNIT_ERROR] => {
                let name = Expr::Text(one.written().to_owned());
                self.help(Helper::StopUnit, vec![made, name, line])
            }
            _ => self.help(Helper::Stop, vec![made, line]),
        }
    }

    /// Whether a function of another file raises a `ParseError`, which is a type of that file. This file
    /// makes its own out of it.
    fn parses_elsewhere(&mut self, call: &program::Expr, raises: &[String]) -> bool {
        let of = match &call.kind {
            ExprKind::Call { function, .. } => self.made_by(function).unwrap_or(function),
            ExprKind::CallMethod { class, .. } => class,
            ExprKind::CallStatic(one) => &one.class,
            _ => return false,
        };
        self.parse_from(of, raises)
    }

    /// Notes the conversion from a foreign file's `ParseError` to this file's type.
    pub fn parse_from(&mut self, of: &str, raises: &[String]) -> bool {
        let Some((path, _)) =
            of.rsplit_once("::").filter(|_| raises.iter().any(|one| one == PARSE))
        else {
            return false;
        };

        self.parses.insert(format!("{path}::{PARSE}"));
        self.needs(Helper::ParseError);
        true
    }

    /// The class of which a function makes an object by its `__init__`.
    fn made_by<'a>(&self, function: &'a str) -> Option<&'a str> {
        function.strip_suffix("::new").filter(|class| self.field_names.contains_key(*class))
    }

    /// The name under which the errors of a function are known.
    pub fn errors_of(&self, function: &str) -> String {
        match self.made_by(function) {
            Some(class) => full_name(INIT, Some(class)),
            None => function.to_owned(),
        }
    }

    /// The function that supplies the error set of a call.
    fn error_source(&self, call: &program::Expr) -> Option<String> {
        match &call.kind {
            ExprKind::Call { function, .. } => Some(self.errors_of(function)),
            ExprKind::CallMethod { class, name, .. } => Some(full_name(name, Some(class))),
            ExprKind::CallStatic(one) => Some(full_name(&one.name, Some(&one.class))),
            _ => None,
        }
    }

    /// Where each error of a call goes, by a pattern for it. A `ParseError` may be the one of another file.
    fn ways(
        &mut self,
        call: &program::Expr,
        raises: &[String],
        exit: Exit,
        is_near: bool,
    ) -> Vec<(String, Expr)> {
        let name = self.plan.free("error");
        let error = Expr::Name(name.clone());

        let set = match raises.len() {
            0 | 1 => None,
            _ => self.error_source(call).and_then(|name| self.sets.get(&name).cloned()),
        };

        let is_together = match exit {
            Exit::Caller => true,
            Exit::Try(number) => self.is_for_all(raises, number),
        };
        let Some(set) = set.filter(|_| !is_together) else {
            let error = if is_near && raises.len() == 1 { own_parse_error(error) } else { error };
            return vec![(name, self.thrown_inside(error, &raises[0], exit, call.span))];
        };

        let ways = raises.iter().map(|one| {
            let pattern = format!("{set}::{}({name})", case_name(one));
            let error = match is_near && one == PARSE {
                true => own_parse_error(error.clone()),
                false => error.clone(),
            };
            (pattern, self.thrown_inside(error, one, exit, call.span))
        });
        ways.collect()
    }

    /// Goes away from where a value would stand.
    pub fn leave(&mut self, how: &Rescue, exit: Exit, span: Span) -> Expr {
        match how {
            Rescue::Other(error) => {
                let made = self.plain(error);
                self.thrown_inside(made, class_of(error), exit, span)
            }
            Rescue::Pass | Rescue::Stop => {
                let line = self.line(span);
                self.help(Helper::Nothing, vec![line])
            }
        }
    }
}

/// The `ParseError` of this file for the one of another.
fn own_parse_error(error: Expr) -> Expr {
    Expr::call("crn::ParseError::from", error)
}

/// The class of an error that is made.
fn class_of(error: &program::Expr) -> &str {
    error.ty.key().unwrap_or_default()
}
