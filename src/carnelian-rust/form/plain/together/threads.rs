//! Scoped workers that start only when the last thread is ready.

use crate::form::plain::together::Parts;
use crate::form::plain::Plain;
use crate::form::rust::Expr;
use crate::steps::Line;

impl Plain<'_> {
    /// Runs the last line locally and collects every result in source order.
    pub(super) fn threads(&mut self, jobs: &[Line], mut calls: Vec<Expr>, parts: &mut Parts) {
        let Some(last) = calls.pop() else { return };
        let scope = self.names.fresh("scope");
        let mut start = String::new();
        let mut values = Vec::new();
        let launch = format!("std::thread::scope(|{scope}| {{ ");
        parts.push(Ok(launch));

        for (job, call) in jobs.iter().zip(calls) {
            let (go, wait) = (self.names.fresh("go"), self.names.fresh("wait"));
            let worker = self.names.fresh("worker");
            let message =
                format!("{}cannot start thread for this call: {{e}}", self.places.said(job.span));
            parts.push(Ok(format!("let ({go}, {wait}) = std::sync::mpsc::channel(); ")));
            parts.push(Ok(format!("let {worker} = std::thread::Builder::new().spawn_scoped({scope}, move || {wait}.recv().ok().map(|()| ")));
            parts.push(Err(call));
            parts.push(Ok(format!(")).unwrap_or_else(|e| panic!({message:?})); ")));

            start.push_str(&format!("{go}.send(()).unwrap(); "));
            values.push(format!(
                "{worker}.join().unwrap_or_else(|stop| std::panic::resume_unwind(stop)).unwrap()"
            ));
        }

        let local = self.names.fresh("local");
        parts.push(Ok(format!("{start}let {local} = ")));
        parts.push(Err(last));
        values.push(local);
        parts.push(Ok(format!("; ({},) }})", values.join(", "))));
    }
}
