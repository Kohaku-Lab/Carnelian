//! Independent futures driven on the calling task until all cleanup has finished.

use crate::form::plain::together::Parts;
use crate::form::plain::Plain;
use crate::form::rust::{Expr, Stmt, StmtKind};
use crate::steps::{Line, Step};

/// One pending branch, including the identity of the failure requesting cancellation.
fn poll(job: &Line, done: &str, failed: &str, pending: &str, track: bool) -> Stmt {
    let signal = if matches!(job.step, Step::Try { .. }) {
        let remember = if track { format!("trigger.set({}); ", job.number) } else { String::new() };
        format!("if matches!(value, Some(Err(_))) && !{failed}.replace(true) {{ {remember}cx.waker().wake_by_ref(); }}")
    } else {
        String::new()
    };

    let poll = format!(
        "if {done}.is_none() {{
        match std::future::Future::poll({pending}.as_mut(), cx) {{
            std::task::Poll::Ready(value) => {{ {signal} {done} = Some(value); }}
            std::task::Poll::Pending => ready = false,
        }}
    }} "
    );
    Stmt { kind: StmtKind::Rust(poll), span: job.span }
}

impl<'a> Plain<'a> {
    /// Starts all the waits, reporting cancellation from either the parent or a sibling.
    pub(super) fn waiting_group(&mut self, jobs: &[Line], calls: Vec<Expr>, parts: &mut Parts) {
        let parent =
            if self.jobs.cooperative && !self.jobs.shielded { " || __crn_cancel()" } else { "" };
        parts.push(Ok("{ ".into()));
        let failed = self.names.fresh("cancelled");
        let cancel = self.names.fresh("cancel");
        parts.push(Ok(format!("let {failed} = std::cell::Cell::new(false); ")));
        parts.push(Ok(format!("let {cancel} = || {failed}.get(){parent}; ")));

        let track = jobs.iter().any(|job| self.cleanup_of(job).is_some());
        if track {
            parts.push(Ok("let trigger = std::cell::Cell::new(usize::MAX); ".into()));
        }
        let mut polls = Vec::new();
        let mut results = String::new();

        for (job, call) in jobs.iter().zip(calls) {
            if self.cleanup_of(job).is_some() {
                parts.push(Ok(format!(
                    "let __cleanup{} = std::cell::RefCell::new(None); ",
                    job.number
                )));
            }

            let pending = self.names.fresh("pending");
            let done = self.names.fresh("done");
            let future = self.cancellable(job, call, &format!("&{cancel}"));
            parts.push(Ok(format!("let mut {pending} = std::pin::pin!(")));
            parts.push(Err(future));
            parts.push(Ok(format!("); let mut {done} = None; ")));

            polls.push(poll(job, &done, &failed, &pending, track));
            if self.cleanup_of(job).is_some() {
                results.push_str(&format!(
                    "({done}.take().unwrap(), __cleanup{}.take(), trigger.get()), ",
                    job.number
                ));
            } else {
                results.push_str(&format!("{done}.take().unwrap(), "));
            }
        }

        parts.push(Ok("std::future::poll_fn(|cx| { let mut ready = true; ".into()));
        parts.push(Err(Expr::block(polls, Expr::Unit)));
        parts.push(Ok(format!(
            "; if ready {{ std::task::Poll::Ready(({results})) }} else {{ std::task::Poll::Pending }}
        }}).await }}"
        )));
    }

    /// Checks real failures before opening any cancelled slot, then publishes the results.
    pub(super) fn completed(&mut self, jobs: &'a [Line], names: &[String]) -> Vec<Stmt> {
        let mut out = self.cleanup_results(jobs, names);
        for (job, name) in jobs.iter().zip(names) {
            let Step::Try { does, error, failed, .. } = &job.step else { continue };
            (self.span, self.number) = (job.span, job.number);
            let condition = Expr::name(&format!("matches!(&{name}, Some(Err(_)))"));
            self.jobs.joined.insert(job.number, format!("{name}.unwrap()"));
            let lines = self.tries(job, None, does, *error, failed);
            let mut body: Vec<_> = lines.into_iter().map(|kind| self.at_hand(kind)).collect();
            body.push(self.at_hand(StmtKind::Value(Expr::name("unreachable!()"))));
            out.push(self.at_hand(StmtKind::If { condition, body, otherwise: vec![] }));
        }

        if self.jobs.cooperative && !self.jobs.shielded {
            let condition = Expr::name("__crn_cancel()");
            let body = self.cancellation(&jobs[0].step);
            out.push(self.at_hand(StmtKind::If { condition, body, otherwise: vec![] }));
        }
        for (job, name) in jobs.iter().zip(names) {
            self.jobs.resumed.insert(job.number, format!("{name}.unwrap()"));
        }
        let was = std::mem::replace(&mut self.jobs.shielded, true);
        out.extend(self.in_block(jobs, false));
        self.jobs.shielded = was;
        out
    }
}
