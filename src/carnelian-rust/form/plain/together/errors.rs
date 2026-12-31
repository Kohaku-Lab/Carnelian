//! One failure path for every fallible call in an admitted row.

use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Helper, StmtKind};
use crate::imports::UNIT_ERROR;
use crate::steps::{Does, Line, Slot, Step, Way};

/// Calls that may fail during one row, excluding handlers and nested workers.
pub(super) fn sources<'a>(work: &'a [Line], found: &mut Vec<&'a Line>) {
    for line in work {
        match &line.step {
            Step::Try { .. } => found.push(line),
            Step::Choose { yes, no, .. } => {
                sources(yes, found);
                sources(no, found);
            }
            _ => {}
        }
    }
}

impl<'a> Plain<'a> {
    /// The concrete error carried out of a fallible call, before any outer conversion.
    fn row_error(&self, line: &Line) -> String {
        let Step::Try { does, error, .. } = &line.step else { return "_".into() };
        if let Some(path) = self.imported_parse(line) {
            return path;
        }
        if let Some(name) = self.raised(line, does) {
            if let Some(ty) = self.errors.lookup(&name) {
                return ty.to_owned();
            }
        }

        match self.errors_in(*error).as_slice() {
            [one] if one == UNIT_ERROR => "()".into(),
            [one] => self.errors.type_of(self.program, one),
            _ => "_".into(),
        }
    }

    /// A parsing error from another module has that module's concrete type until it is handled.
    fn imported_parse(&self, line: &Line) -> Option<String> {
        let Step::Try { does, error, .. } = &line.step else { return None };
        if self.errors_in(*error) != ["ParseError"] {
            return None;
        }
        let name = self.raised(line, does)?;
        let (path, _) = name.rsplit_once("::")?;
        (path != "crn").then(|| format!("{path}::ParseError"))
    }

    /// A single error needs no wrapper. Several keep the site that supplied each error.
    pub(super) fn row_errors(&mut self, sites: &[&Line], out: &mut Vec<StmtKind>) -> String {
        match sites {
            [] => return "std::convert::Infallible".into(),
            [one] => return self.row_error(one),
            _ => {}
        }

        let name = self.names.fresh("ItemError");
        let cases = sites
            .iter()
            .enumerate()
            .map(|(at, job)| {
                let case = format!("Call{}", at + 1);
                self.jobs.tags.insert(job.number, format!("{name}::{case}"));
                (case, self.row_error(job))
            })
            .collect();
        out.push(StmtKind::OneOf { name: name.clone(), cases, is_read: true });
        name
    }

    /// Opens the first failure at its original site after the other jobs finish.
    pub(super) fn several_rows(&mut self, sites: &[&'a Line], into: Slot, all: Expr) -> StmtKind {
        let value = self.kept(into, Expr::name("values"));
        let good = Arm { pattern: "Ok(values)".into(), guard: None, body: self.last(value) };
        let mut arms = vec![good];
        for &job in sites {
            let Step::Try { does, error, failed, .. } = &job.step else { continue };
            (self.span, self.number) = (job.span, job.number);
            let tag = self.jobs.tags.remove(&job.number).unwrap_or_default();
            let binding = self.names.of(*error).to_owned();
            let pattern = format!("Err({tag}({binding}))");
            if let Some(name) = self.raised(job, does) {
                self.raised_by.insert(*error, name);
            }

            let mut body = match failed.as_slice() {
                [Line { step: Step::Leave { to: Way::Stop, .. }, .. }] => {
                    let end = self.row_stop(does, *error, &binding);
                    self.last(end)
                }
                _ => self.lines(failed),
            };

            if let Some(path) = self.imported_parse(job) {
                self.parses.insert(path);
                self.needs(Helper::ParseError);
                let value = Some(Expr::call("crn::ParseError::from", Expr::name(&binding)));
                let kind = StmtKind::Let { mutable: false, name: binding, ty: None, value };
                body.insert(0, self.at_hand(kind));
            }

            arms.push(Arm { pattern, guard: None, body });
        }
        let takes = Some(self.takes(&[into]));
        StmtKind::Match { takes, subject: all, arms, at: None }
    }

    /// A stopped row reports the call that failed, not the collection site.
    fn row_stop(&mut self, does: &Does, error: Slot, binding: &str) -> Expr {
        let line = self.places.line(self.span);
        let made = Expr::call("Err", Expr::name(binding));
        if let Does::Crate(call) = does.itself() {
            if self.errors_in(error).as_slice() == [UNIT_ERROR] {
                let name = Expr::Text(call.written().to_owned());
                return self.help(Helper::StopUnit, vec![made, name, line]);
            }
        }
        self.help(Helper::Stop, vec![made, line])
    }
}
