//! One worker computation for each prepared input row.

use crate::form::plain::together::errors::sources;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::layout;
use crate::steps::{Line, Step};
use crate::types::Type;

impl<'a> Plain<'a> {
    /// A bounded or asynchronous collection of results, in the order of the inputs.
    pub fn batch(&mut self, line: &'a Line) -> Vec<StmtKind> {
        let Step::Batch { params, work, into, waits, .. } = &line.step else { return vec![] };
        let Some((emit, work)) = work.split_last() else { return vec![] };
        let input = self.given(line, 0);
        let names = params.iter().map(|&slot| self.names.of(slot)).collect::<Vec<_>>();
        let pattern = match names.as_slice() {
            [one] => (*one).to_owned(),
            _ => format!("({})", names.join(", ")),
        };

        let mut lines = Vec::new();
        let mut sites = Vec::new();
        sources(work, &mut sites);
        let error = self.row_errors(&sites, &mut lines, *waits);
        let item = self.row(work, emit, *waits, &error);
        (self.span, self.number) = (line.span, line.number);

        let all = if *waits {
            self.async_batch(line, input, pattern, item, &mut lines)
        } else {
            let worker = self.worker(pattern, item, *into, &error);
            let delivered = matches!(sites.as_slice(), [one] if self.delivered(one));
            let where_at = Expr::Text(self.places.said(line.span));
            let result = self.help(Helper::Workers, vec![input, worker, where_at]);

            if delivered {
                self.receive_error(result)
            } else {
                result
            }
        };

        match sites.as_slice() {
            [] => {
                let value = self.kept(*into, all.method("unwrap", vec![]));
                lines.push(self.fill(*into, value));
            }
            [one] => lines.extend(self.batch_result(one, *into, all)),
            _ => lines.push(self.several_rows(&sites, *into, all, *waits)),
        }
        lines
    }

    /// The closure of a worker, with its own error type.
    fn worker(&self, pattern: String, item: Expr, into: usize, error: &str) -> Expr {
        let params = vec![pattern];
        let Type::List(ty) = &self.body.slots[into].ty else {
            return Expr::Closure { params, value: Box::new(item) };
        };
        let gives = Some(format!("Result<{}, {error}>", layout::stored(ty)));
        let (mut body, last) = match item {
            Expr::Block { body, value, .. } => (body, *value),
            value => (vec![], value),
        };
        body.push(self.at_hand(StmtKind::Last(last)));
        Expr::Function { params, gives, body }
    }

    /// The lines for one row, with everything that it waits for.
    fn row(&mut self, work: &'a [Line], emit: &Line, waits: bool, error: &str) -> Expr {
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
        let ok = if waits { format!("Ok::<_, {error}>") } else { "Ok".into() };
        let result = Expr::call(&ok, self.given(emit, 1));
        Expr::block(body, if waits { Expr::call("Some", result) } else { result })
    }

    /// The rows of an async comprehension, each a future.
    fn async_batch(
        &mut self,
        line: &'a Line,
        input: Expr,
        pattern: String,
        item: Expr,
        lines: &mut Vec<StmtKind>,
    ) -> Expr {
        let Step::Batch { work, .. } = &line.step else { return self.no_rust("a missing batch") };
        let drains = work.iter().any(|job| self.cleanup_of(job).is_some());
        let channel = if drains { ", __crn_cleanup" } else { "" };
        let worker = Expr::Written(vec![
            Ok(format!("async |{pattern}, __crn_cancel{channel}| ")),
            Err(item),
        ]);

        let outer = self.jobs.cooperative && !self.jobs.shielded;
        let parent = Expr::name(if outer { "__crn_cancel" } else { "&|| false" });
        let waits = if drains {
            self.draining(line, work, input, worker, parent, lines)
        } else {
            self.help(Helper::Waiting, vec![input, worker, parent]).awaited()
        };

        if outer {
            let name = self.names.fresh("received");
            let otherwise = self.cancellation(&line.step);
            lines.push(StmtKind::LetSome { name: name.clone(), value: waits, otherwise });
            Expr::Name(name)
        } else {
            waits.method("unwrap", vec![])
        }
    }

    /// What a row gives: its item, or the error of one of its calls.
    pub fn row_result(&mut self, line: &Line, into: Option<usize>, call: Expr) -> Vec<StmtKind> {
        let call = if self.jobs.cooperative { call } else { self.send_error(line, call) };
        let call = match self.jobs.tags.get(&self.number) {
            Some(tag) => call.method("map_err", vec![Expr::name(tag)]),
            None => call,
        };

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
