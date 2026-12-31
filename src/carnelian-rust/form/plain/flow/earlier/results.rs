//! A return or an error headed straight to the caller needs only the caller's result.

use crate::form::plain::flow::Frame;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::program::{Exit, FileCall, RustName};
use crate::steps::{Does, Line, Make, Step, Way};

impl<'a> Plain<'a> {
    /// A file or manager that closes with one concrete error passed on to the caller.
    pub(super) fn result_scope(
        &mut self,
        way: usize,
        body: &'a [Line],
        closes: &'a [Line],
    ) -> Option<Vec<Stmt>> {
        if !self.begins.before(self.number).is_empty()
            || crate::steps::ends(body)
            || self.jobs.cooperative
            || self.output.is_some()
            || self.frames.iter().any(|f| !matches!(f, Frame::Way(_) | Frame::Result(_)))
        {
            return None;
        }

        let last = closes.last()?;
        let Step::Try { does, error, failed, .. } = &last.step else { return None };
        if !matches!(failed.last()?.step, Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) } if s == *error)
        {
            return None;
        }

        let ty = self.errors_in(*error);
        if ty.len() != 1 || !self.portable_history(&ty[0]) {
            return None;
        }

        let manager = matches!(does, Does::Method { name, .. } if name == "__exit__");
        let file = matches!(does, Does::Crate(call) if matches!(call.name, RustName::OfFile(FileCall::Close)));
        if !file && !manager {
            return None;
        }
        if !closes[..closes.len() - 1]
            .iter()
            .all(|l| matches!(l.step, Step::Make { what: Make::Failed | Make::Exception, .. }))
        {
            return None;
        }

        let function = self.raises.several.as_ref()?;
        let cases = self.cases_of(function);
        if cases.iter().any(|(name, _)| name.contains("::") || !self.portable_history(name)) {
            return None;
        }
        let ty = self.errors.lookup(function)?.to_owned();
        if !self.program.needs.contexts || !self.only_returns(body, &mut vec![]) {
            return None;
        }
        Some(self.closed_result(way, body, last, &ty, closes.len() > 1))
    }

    /// All jumps outside the body are returns, or errors in the declared set.
    fn only_returns(&self, lines: &[Line], local: &mut Vec<Way>) -> bool {
        for line in lines {
            let start = local.len();
            match &line.step {
                Step::Leave { to, .. } if local.contains(to) => continue,
                Step::Leave { to: Way::Caller | Way::Never | Way::Stop, .. } => continue,
                Step::Leave { to: Way::Failed(Exit::Caller), with: Some(s) }
                    if self.errors_in(*s).len() == 1 =>
                {
                    continue
                }

                Step::Leave { .. } | Step::Batch { .. } | Step::Together(_) => return false,
                Step::Make { what: Make::Closure { .. }, .. } => continue,
                Step::Loop { way, .. } => local.extend([Way::Behind(*way), Way::Again(*way)]),
                Step::Catch { number, .. } => local.push(Way::Failed(Exit::Try(*number))),
                _ => {}
            }
            for block in line.step.below() {
                if !self.only_returns(block, local) {
                    return false;
                }
            }
            local.truncate(start);
        }
        true
    }

    /// A nested body can forward the result of closing straight to its enclosing block.
    fn closed_result(
        &mut self,
        way: usize,
        body: &'a [Line],
        close: &'a Line,
        ty: &str,
        observes: bool,
    ) -> Vec<Stmt> {
        let label = format!("close{way}");
        self.frames.push(Frame::Result(label.clone()));
        let mut lines = self.lines(body);
        let mut out = self.keep_resources(&mut lines);
        self.frames.pop();
        let left = self.names.fresh("left");
        let has_return = returns(body);
        let ordinary = if has_return { Expr::name("None") } else { Expr::Unit };
        let end = Some(Box::new(Expr::call("Ok", ordinary)));

        let value = Expr::Labelled { label, body: lines, end };
        out.push(self.at_hand(StmtKind::Let {
            name: left.clone(),
            mutable: false,
            ty: Some(format!("Result<_, {ty}>")),
            value: Some(value),
        }));

        (self.span, self.number) = (close.span, close.number);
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

        let closed = Expr::Written(vec![
            Ok("crn::closed(".into()),
            Err(Expr::name(&left)),
            Ok(format!(", {params}")),
            Err(call),
            Ok(")".into()),
        ]);

        let next = self.next_after(closed, has_return);
        out.push(self.at_hand(StmtKind::Value(next)));
        out
    }

    /// The return value or failure continues to its parent or the caller.
    fn next_after(&mut self, closed: Expr, has_return: bool) -> Expr {
        let outer = self.frames.iter().rev().find_map(|f| {
            if let Frame::Result(label) = f {
                Some(label)
            } else {
                None
            }
        });

        if let Some(label) = outer {
            let ready = self.names.fresh("closed");
            let tail = if has_return {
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
        }
    }
}

/// Whether the body has an explicit return in addition to normal completion.
fn returns(lines: &[Line]) -> bool {
    lines.iter().any(|line| match &line.step {
        Step::Leave { to: Way::Caller, .. } => true,
        Step::Make { what: Make::Closure { .. }, .. } => false,
        step => step.below().into_iter().any(returns),
    })
}
