//! Cleanup failures delivered after a group has drained all its pending branches.

use crate::form::plain::flow::{closing, Frame};
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::program::Exit;
use crate::steps::{Line, Step, Way};

impl Plain<'_> {
    /// The handler outside the group that first accepts an error of this type.
    fn cleanup_exit(&self, name: &str) -> Exit {
        for frame in self.frames.iter().rev() {
            if let Frame::Catch(number) = frame {
                let is_for = |one: &String| {
                    self.program.is_below(name, one) || self.program.is_below(one, name)
                };
                if self.caught.get(number).is_some_and(|set| set.iter().any(is_for)) {
                    return Exit::Try(*number);
                }
            }
        }
        Exit::Caller
    }

    /// Leaves with the first error of closing in source order, if there is one.
    pub(super) fn cleanup_results(&mut self, jobs: &[Line], names: &[String]) -> Vec<Stmt> {
        let mut out = Vec::new();
        for (job, name) in jobs.iter().zip(names) {
            if self.cleanup_of(job).is_none() {
                continue;
            }

            let mutable = if jobs
                .iter()
                .any(|other| other.number != job.number && self.cleanup_of(other).is_some())
            {
                "mut "
            } else {
                ""
            };

            let binding = format!("({name}, {mutable}__closed{0}, _trigger{0})", job.number);
            let kind = StmtKind::Let {
                mutable: false,
                name: binding,
                ty: None,
                value: Some(Expr::name(name)),
            };
            out.push(self.at_hand(kind));
        }

        let can_fail = jobs.iter().any(|job| matches!(job.step, Step::Try { .. }));
        if !can_fail && !self.jobs.cooperative {
            return out;
        }

        for job in jobs {
            let Some(errors) = self.cleanup_of(job).cloned() else { continue };
            let source = format!("__closed{}", job.number);
            for error in errors {
                let ty = self.errors.type_of(self.program, &error);
                let test = format!("{source}.as_ref().is_some_and(|e| e.is::<{ty}>())");
                let condition = Expr::name(&test);
                let current = format!("*{source}.unwrap().downcast::<{ty}>().unwrap()");

                let body = self.close_branch(jobs, names, job.number, &error, &current);
                out.push(self.at_hand(StmtKind::If { condition, body, otherwise: vec![] }));
            }
        }
        out
    }

    /// The selected error and the remaining errors, each retained once in branch order.
    fn close_branch(
        &mut self,
        jobs: &[Line],
        names: &[String],
        chosen: usize,
        error: &str,
        current: &str,
    ) -> Vec<Stmt> {
        let local = self.program.causes.local.contains_key(error);
        let mut text = String::from("let mut earlier = Vec::new();");
        for (job, name) in jobs.iter().zip(names) {
            if chosen == job.number {
                continue;
            }

            if let Some(errors) = self.cleanup_of(job) {
                let source = format!("__closed{}", job.number);
                for other in errors {
                    let ty = self.errors.type_of(self.program, other);
                    let history = self.prior(other, "previous", local);
                    text.push_str(&format!("if {source}.as_ref().is_some_and(|e| e.is::<{ty}>()) {{ let previous = *{source}.take().unwrap().downcast::<{ty}>().unwrap(); earlier.extend({history}); }}"));
                }
            }

            if let Step::Try { error, does, .. } = &job.step {
                self.note_raised(job, does, *error);
                let history =
                    self.by_error(*error, "previous", |ty, value| self.prior(ty, value, local));
                text.push_str(&format!(
                    "if _trigger{chosen} == {} {{ if let Some(Err(previous)) = {name} {{ earlier.extend({history}); }} }}", job.number
                ));
            }
        }

        let value = if error == "ParseError" && !self.program.needs.parse_history {
            Expr::name(current)
        } else {
            let joined = closing::attach(error, "closing", "earlier", true);
            Expr::name(&format!("{{ let closing = {current}; {text} {joined} }}"))
        };
        if jobs.iter().all(|job| !matches!(job.step, Step::Try { .. })) {
            return self.deliver(Way::Cancelled, Some(chosen), Some(value), Some(error));
        }
        self.exit_group(chosen, error, value)
    }

    /// Leaves a group with the chosen error, by the cancellation of the parent if that is under way.
    pub(super) fn exit_group(&mut self, chosen: usize, error: &str, value: Expr) -> Vec<Stmt> {
        let mut lines = Vec::new();
        if self.jobs.cooperative && !self.jobs.shielded {
            let body = self.deliver(Way::Cancelled, Some(chosen), Some(value.clone()), Some(error));
            let condition = Expr::name("__crn_cancel()");
            lines.push(self.at_hand(StmtKind::If { condition, body, otherwise: Vec::new() }));
        }
        let end = Way::Failed(self.cleanup_exit(error));
        lines.extend(self.deliver(end, Some(chosen), Some(value), Some(error)));
        lines
    }
}
