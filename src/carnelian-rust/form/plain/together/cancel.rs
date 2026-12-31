//! Cancellation through nested calls, including the scopes around each waiting point.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, Stmt, StmtKind};
use crate::steps::{Does, Line, Step};

impl<'a> Plain<'a> {
    /// An ordinary return, distinct from the absence of a result after cancellation.
    pub fn returned(&self, value: Option<Expr>) -> StmtKind {
        if self.jobs.cooperative {
            StmtKind::Return(Some(Expr::call("Some", value.unwrap_or(Expr::Unit))))
        } else {
            StmtKind::Return(value)
        }
    }

    /// A pending call in a branch. Only a foreign future may be dropped directly.
    pub fn waiting_call(&mut self, line: &'a Line) -> Vec<Stmt> {
        let result = self.names.fresh("returned");
        let call = self.made(line);
        let future = self.cancellable(line, call, "__crn_cancel");
        let otherwise = self.cancellation(&line.step);
        (self.span, self.number) = (line.span, line.number);
        let step = StmtKind::LetSome { name: result.clone(), value: future.awaited(), otherwise };
        let mut out = vec![self.at_hand(step)];
        self.jobs.joined.insert(line.number, result);

        let after = match &line.step {
            Step::Try { into, does, error, failed, .. } => {
                self.tries(line, *into, does, *error, failed)
            }
            _ => self.single(line),
        };
        out.extend(after.into_iter().map(|kind| self.at_hand(kind)));
        out
    }

    /// What runs on the cancellation edge of a pending wait.
    pub(super) fn cancellation(&mut self, step: &Step) -> Vec<Stmt> {
        match step.cancelled() {
            Some(Step::Leave { to, with }) => self.leave_with(to, with, None),
            _ => Vec::new(),
        }
    }

    /// The future of a call with its cancellation signal.
    pub(super) fn cancellable(&mut self, line: &Line, call: Expr, signal: &str) -> Expr {
        let Expr::Await(future) = call else { return self.no_rust("this wait in a group") };
        let internal = matches!(
            &line.step,
            Step::Call { does: Does::Await(_), .. } | Step::Try { does: Does::Await(_), .. }
        );
        if !internal {
            return self.help(Helper::Leaf, vec![*future, Expr::name(signal)]);
        }

        let mut future = *future;
        let (name, args) = match &mut future {
            Expr::Call { function, args } => (function, args),
            Expr::Method { name, args, .. } => (name, args),
            _ => return self.no_rust("this await in a group"),
        };
        let path = name.split("::<").next().unwrap_or(name);
        let at = path.rfind("::").map_or(0, |at| at + 2);
        name.replace_range(at..at + usize::from(name[at..].starts_with("r#")) * 2, "__crn_wait_");
        args.push(Expr::name(signal));
        future
    }
}
