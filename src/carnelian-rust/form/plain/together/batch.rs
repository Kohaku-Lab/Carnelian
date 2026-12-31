//! One worker computation for each prepared input row.

use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::steps::{Line, Step};

impl<'a> Plain<'a> {
    /// A bounded or asynchronous collection of results, in the order of the inputs.
    pub fn batch(&mut self, line: &'a Line) -> Vec<StmtKind> {
        let Step::Batch { params, work, into, waits, .. } = &line.step else { return vec![] };
        let Some((emit, work)) = work.split_last() else { return vec![] };
        let input = self.given(line, 0);
        let names = params.iter().map(|&slot| self.names.of(slot)).collect::<Vec<_>>();
        let pattern = format!("({},)", names.join(", "));
        let fallible = work.iter().find(|one| matches!(one.step, Step::Try { .. }));
        let item = self.row(work, emit, *waits, fallible.is_some());

        (self.span, self.number) = (line.span, line.number);
        let mut lines = Vec::new();
        let all = if *waits {
            self.async_batch(line, input, pattern, item, &mut lines)
        } else {
            let worker = Expr::Closure { params: vec![pattern], value: Box::new(item) };
            let where_at = Expr::Text(self.places.said(line.span));
            self.help(Helper::Workers, vec![input, worker, where_at])
        };

        if let Some(job) = fallible {
            lines.extend(self.batch_result(job, *into, all));
        } else {
            let value = self.kept(*into, all.method("unwrap", vec![]));
            lines.push(self.fill(*into, value));
        }
        lines
    }

    /// The whole row, including argument waits and failures, belongs to the job.
    fn row(&mut self, work: &'a [Line], emit: &Line, waits: bool, fails: bool) -> Expr {
        let outer = std::mem::replace(&mut self.jobs.cooperative, waits);
        let shield = std::mem::take(&mut self.jobs.shielded);
        let frames = std::mem::take(&mut self.frames);
        let previous = std::mem::replace(&mut self.jobs.row, true);
        let body = self.lines(work);
        self.jobs.row = previous;
        self.frames = frames;
        self.jobs.shielded = shield;
        self.jobs.cooperative = outer;

        (self.span, self.number) = (emit.span, emit.number);
        let ok = if fails { "Ok" } else { "Ok::<_, std::convert::Infallible>" };
        let result = Expr::call(ok, self.given(emit, 1));
        Expr::block(body, if waits { Expr::call("Some", result) } else { result })
    }

    /// A future for each accepted binding. The closure runs only on admission.
    fn async_batch(
        &mut self,
        line: &'a Line,
        input: Expr,
        pattern: String,
        item: Expr,
        lines: &mut Vec<StmtKind>,
    ) -> Expr {
        let worker =
            Expr::Written(vec![Ok(format!("async |{pattern}, __crn_cancel| ")), Err(item)]);
        let outer = self.jobs.cooperative && !self.jobs.shielded;
        let parent = Expr::name(if outer { "__crn_cancel" } else { "&|| false" });
        let waits = self.help(Helper::Waiting, vec![input, worker, parent]).awaited();

        if outer {
            let name = self.names.fresh("received");
            let otherwise = self.cancellation(&line.step);
            lines.push(StmtKind::LetSome { name: name.clone(), value: waits, otherwise });
            Expr::Name(name)
        } else {
            waits.method("unwrap", vec![])
        }
    }

    /// A row reports an error to the scheduler, not the surrounding handler.
    pub fn row_result(&mut self, into: Option<usize>, call: Expr) -> Vec<StmtKind> {
        let value = if self.jobs.cooperative {
            Expr::Written(vec![
                Ok("match ".into()),
                Err(call),
                Ok(" { Ok(value) => value, Err(error) => return Some(Err(error)) }".into()),
            ])
        } else {
            Expr::Try(Box::new(call))
        };

        match into {
            Some(slot) => {
                let value = self.kept(slot, value);
                vec![self.fill(slot, value)]
            }
            None => vec![StmtKind::Value(value)],
        }
    }

    /// Handles the first failure after every worker has finished.
    fn batch_result(&mut self, job: &'a Line, into: usize, all: Expr) -> Vec<StmtKind> {
        let Step::Try { does, error, failed, .. } = &job.step else { return vec![] };
        let name = self.names.fresh("completed");
        self.jobs.joined.insert(job.number, name.clone());
        let got = StmtKind::Let { name, mutable: false, ty: None, value: Some(all) };
        let mut lines = vec![got];
        lines.extend(self.tries(job, Some(into), does, *error, failed));
        lines
    }
}
