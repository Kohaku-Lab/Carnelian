//! Failures from cancelled rows of an asynchronous comprehension.

use std::collections::BTreeSet;

use crate::form::plain::flow::earlier;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Helper, StmtKind};
use crate::steps::{Line, Step};

impl Plain<'_> {
    /// A cleanup channel for each admitted row. Only failures occupy the shared list.
    pub(super) fn draining(
        &mut self,
        line: &Line,
        work: &[Line],
        input: Expr,
        worker: Expr,
        parent: Expr,
        lines: &mut Vec<StmtKind>,
    ) -> Expr {
        let mut sites = Vec::new();
        super::errors::sources(work, &mut sites);
        let parent_only = sites.is_empty();
        let skip = parent_only && (!self.jobs.cooperative || self.jobs.shielded);
        let selected = self.names.fresh(if skip { "_closing_rows" } else { "closing_rows" });
        let failed = self.names.fresh(if parent_only { "_failed_row" } else { "failed_row" });

        let result = self.names.fresh("row_results");
        self.needs(Helper::Waiting);
        let call = self.help(Helper::DrainRows, vec![input, worker, parent]);
        lines.push(StmtKind::Let {
            name: format!("({result}, {selected}, {failed})"),
            value: Some(call.awaited()),
            mutable: false,
            ty: None,
        });

        if skip {
            return Expr::name(&result);
        }
        let errors: BTreeSet<_> =
            work.iter().filter_map(|job| self.cleanup_of(job)).flatten().cloned().collect();
        for error in &errors {
            let ty = self.errors.type_of(self.program, error);
            let test = format!("{selected}.first().is_some_and(|(_, e)| e.is::<{ty}>())");
            let source = (&*selected, &*result, &*failed);
            let text = self.row_failure(error, &errors, &sites, source);

            let body = if parent_only {
                self.deliver(
                    crate::steps::Way::Cancelled,
                    Some(line.number),
                    Some(text),
                    Some(error),
                )
            } else {
                self.exit_group(line.number, error, text)
            };
            lines.push(StmtKind::If { condition: Expr::name(&test), body, otherwise: vec![] });
        }
        Expr::name(&result)
    }

    /// The first failing cleanup and the remaining failures, in row order.
    fn row_failure(
        &mut self,
        error: &str,
        errors: &BTreeSet<String>,
        sites: &[&Line],
        source: (&str, &str, &str),
    ) -> Expr {
        let (selected, result, failed) = source;
        let parent_only = sites.is_empty();
        let ty = self.errors.type_of(self.program, error);
        let mut text = format!("{{ let mut rest = {selected}.into_iter(); let closing = *rest.next().unwrap().1.downcast::<{ty}>().unwrap();");
        let local = self.program.causes.local.contains_key(error);

        text.push_str("let mut earlier = Vec::new();");
        if parent_only {
            text.push_str("for (_, error) in rest {");
        } else {
            let history = self.row_history(sites, local);
            text.push_str(&format!(
                "let mut original = {result}.and_then(Result::err).map(|previous| {history});"
            ));
            text.push_str(&format!("for (index, error) in rest {{ if index > {failed} {{ earlier.extend(original.take().into_iter().flatten()); }}"));
        }

        for other in errors {
            let ty = self.errors.type_of(self.program, other);
            let history = self.prior(other, "previous", local);
            text.push_str(&format!("if error.is::<{ty}>() {{ let previous = *error.downcast::<{ty}>().unwrap(); earlier.extend({history}); continue; }}"));
        }
        text.push('}');
        if !parent_only {
            text.push_str("earlier.extend(original.into_iter().flatten()); ");
        }
        text.push_str(&earlier::attach(error, "closing", "earlier", true));
        text.push('}');

        Expr::name(&text)
    }

    /// The ordinary failure that requested cancellation of the remaining rows.
    fn row_history(&mut self, sites: &[&Line], local: bool) -> String {
        let mut arms = Vec::new();
        for job in sites {
            let Step::Try { does, error, .. } = &job.step else { continue };
            if let Some(key) = self.raised(job, does) {
                self.raised_by.insert(*error, key);
            }
            let history =
                self.by_error(*error, "previous", |ty, value| self.prior(ty, value, local));
            if sites.len() == 1 {
                return history;
            }

            let tag = &self.jobs.tags[&job.number];
            arms.push(format!("{tag}(previous) => {history}"));
        }
        format!("match previous {{ {} }}", arms.join(", "))
    }
}
