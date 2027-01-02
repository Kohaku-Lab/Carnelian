//! A scope that is left only for the caller, closed by `crn::closed`.

use crate::form::plain::flow::Frame;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{ends, Line, Make, Step, Way};

impl<'a> Plain<'a> {
    /// A file, manager or final call that closes with one concrete error passed on to the caller.
    pub(super) fn result_scope(
        &mut self,
        way: usize,
        body: &'a [Line],
        closes: &'a [Line],
    ) -> Option<Vec<Stmt>> {
        if !self.begins.before(self.number).is_empty()
            || self.jobs.cooperative
            || self.output.is_some()
            || self.frames.iter().any(|f| !matches!(f, Frame::Way(_) | Frame::Result { .. }))
        {
            return None;
        }

        let (last, inputs) = closes.split_last()?;
        let Step::Try { error, failed, .. } = &last.step else { return None };
        if last.step.waits() || failed.len() != 1 {
            return None;
        }
        if !matches!(failed.last()?.step, Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) } if s == *error)
        {
            return None;
        }

        let ty = self.errors_in(*error);
        if ty.is_empty() || !ty.iter().all(|err| self.portable_history(err)) {
            return None;
        }

        let cleanup = if ty.len() > 1 { Some(self.walk_error(last)?) } else { None };
        if !inputs.iter().all(prepares_call) {
            return None;
        }

        let ty = if let Some(function) = &self.raises.several {
            let cases = self.cases_of(function);
            if cases.iter().any(|(name, _)| name.contains("::") || !self.portable_history(name)) {
                return None;
            }
            self.errors.lookup(function)?.to_owned()
        } else {
            self.errors.type_of(self.program, &ty[0])
        };

        let mut conversions = Vec::new();
        if !self.program.needs.contexts || !self.only_returns(body, &mut vec![], &mut conversions) {
            return None;
        }
        if let Some(to) = &self.raises.several {
            for from in conversions.iter().chain(&cleanup) {
                self.errors.conversion(from, to)?;
            }
        }
        self.errors.cleanup.borrow_mut().extend(cleanup);
        Some(self.closed_result(way, body, inputs, last, &ty))
    }

    /// Whether the body leaves only with a value or an error for the caller.
    fn only_returns(
        &self,
        lines: &[Line],
        local: &mut Vec<Way>,
        conversions: &mut Vec<String>,
    ) -> bool {
        for line in lines {
            let start = local.len();
            match &line.step {
                Step::Leave { to, .. } if local.contains(to) => continue,
                Step::Leave { to: Way::Caller | Way::Stop, .. } => continue,
                Step::Leave { to: Way::Never | Way::Ended, .. } => continue,
                Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) }
                    if self.errors_in(*s).len() == 1 =>
                {
                    continue
                }

                Step::Try { .. } => {
                    if let Some(name) = self.walk_error(line) {
                        conversions.push(name);
                        continue;
                    }
                }

                Step::Leave { .. } | Step::Batch { .. } | Step::Together(_) => return false,
                Step::Make { what: Make::Closure { .. }, .. } => continue,
                Step::Loop { way, .. } => local.extend([Way::Behind(*way), Way::Again(*way)]),
                Step::Catch { number, .. } => local.push(Way::Failed(Exit::Try(*number))),
                _ => {}
            }

            for block in line.step.below() {
                if !self.only_returns(block, local, conversions) {
                    return false;
                }
            }
            local.truncate(start);
        }
        true
    }

    /// The body as a `Result`, given to `crn::closed` with what closes it.
    fn closed_result(
        &mut self,
        way: usize,
        body: &'a [Line],
        inputs: &'a [Line],
        close: &'a Line,
        ty: &str,
    ) -> Vec<Stmt> {
        let label = format!("close{way}");
        let through = !ends(body);
        self.frames.push(Frame::Result { label: label.clone(), through });
        let mut lines = self.lines(body);
        let mut out = self.keep_resources(&mut lines);
        self.frames.pop();
        let left = self.names.fresh("left");
        let has_return = returns(body);
        let ordinary = if has_return { Expr::name("None") } else { Expr::Unit };
        let end = through.then(|| Box::new(Expr::call("Ok", ordinary)));

        let value = Expr::Labelled { label, body: lines, end };
        out.push(self.at_hand(StmtKind::Let {
            name: left.clone(),
            mutable: false,
            ty: Some(format!("Result<_, {ty}>")),
            value: Some(value),
        }));

        let observes = matches!(
            inputs,
            [
                Line { step: Step::Make { what: Make::Failed, .. }, .. },
                Line { step: Step::Make { what: Make::Exception, .. }, .. }
            ]
        );
        if !observes {
            out.extend(self.in_block(inputs, false));
        }

        (self.span, self.number) = (close.span, close.number);
        let closed = self.closing_call(close, &left, observes);
        let next = self.next_after(closed, through, has_return);
        out.push(self.at_hand(next));
        out
    }

    /// The closing call, in a function that gets how the body ended.
    fn closing_call(&mut self, close: &Line, left: &str, observes: bool) -> Expr {
        let mut call = self.made(close);
        let params = if observes {
            if let Expr::Method { args, .. } | Expr::Call { args, .. } = &mut call {
                args.truncate(args.len().saturating_sub(2));
                args.extend([Expr::name("failed"), Expr::name("error")]);
            }
            "|failed, error| "
        } else {
            "|_, _| "
        };

        Expr::Written(vec![
            Ok("crn::closed(".into()),
            Err(Expr::name(left)),
            Ok(format!(", {params}")),
            Err(call),
            Ok(")".into()),
        ])
    }

    /// What follows a closed scope: the next line, or a way out of the scope around it.
    fn next_after(&mut self, closed: Expr, through: bool, has_return: bool) -> StmtKind {
        let outer = self.frames.iter().rev().find_map(|f| match f {
            Frame::Result { label, through } => Some((label, *through)),
            _ => None,
        });

        if !through {
            let Some((label, wrap)) = outer else { return self.returned(Some(closed)) };
            let value = if has_return && wrap {
                closed.method("map", vec![Expr::name("Some")])
            } else {
                closed
            };
            return StmtKind::Value(Expr::Leave {
                label: label.clone(),
                value: Some(Box::new(value)),
            });
        }

        let next = if let Some((label, wrap)) = outer {
            let ready = self.names.fresh("closed");
            let tail = if has_return && !wrap {
                format!(" {{ Ok(None) => (), Ok(Some(v)) => break '{label} Ok(v), Err(e) => break '{label} Err(e) }}")
            } else if has_return {
                format!(" {{ Ok(None) => (), {ready} => break '{label} {ready} }}")
            } else {
                format!(" {{ Ok(()) => (), Err(e) => break '{label} Err(e) }}")
            };

            Expr::Written(vec![Ok("match ".into()), Err(closed), Ok(tail)])
        } else if has_return {
            Expr::Written(vec![
                Ok("if let Some(value) = ".into()),
                Err(closed),
                Ok("? { return Ok(value); }".into()),
            ])
        } else {
            Expr::Try(Box::new(closed))
        };
        StmtKind::Value(next)
    }
}

/// Steps that compute a call's arguments without taking another exit.
fn prepares_call(line: &Line) -> bool {
    !line.step.waits()
        && matches!(
            line.step,
            Step::Make { .. } | Step::Name { .. } | Step::Call { into: Some(_), .. }
        )
}

/// Whether the body has an explicit return in addition to normal completion.
fn returns(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { to: Way::Caller, .. } => true,
        Step::Make { what: Make::Closure { .. }, .. } => false,
        step => step.below().into_iter().any(returns),
    })
}
