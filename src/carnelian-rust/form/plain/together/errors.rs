//! One failure path for every fallible call in an admitted row.

use crate::form::plain::Plain;
use crate::form::rust::{Arm, Expr, Helper, StmtKind};
use crate::imports::UNIT_ERROR;
use crate::layout::parse_error_of;
use crate::steps::{Line, Slot, Step, Way};

pub(super) use crate::steps::row_failures as sources;

impl<'a> Plain<'a> {
    /// Whether the caller must reconstruct a thread-local error after joining.
    pub(super) fn delivered(&self, line: &Line) -> bool {
        let Step::Try { does, .. } = &line.step else { return false };
        does.name().is_some_and(|name| self.program.causes.delivery.contains_key(&name))
    }

    /// A constructor for a local error, carrying only the data of the failure.
    pub(super) fn send_error(&self, line: &Line, call: Expr) -> Expr {
        let Step::Try { does, .. } = &line.step else { return call };
        let Some(name) = does.name() else { return call };
        let Some(options) = self.program.causes.delivery.get(&name) else { return call };
        if options.is_empty() {
            return call.method("map_err", vec![Expr::name("|error| error.__post()")]);
        }

        let ty = self.row_error(line);
        let mut send = String::from("|error| error.__post_with(|payload| { ");
        for name in options {
            send += &self.posted_class(name, &ty);
        }
        send += "unreachable!() })";
        call.method("map_err", vec![Expr::name(&send)])
    }

    /// A fresh, concrete error can carry the values of its fields instead of local handles.
    fn posted_class(&self, name: &str, family: &str) -> String {
        let mut classes = self.program.classes.iter().chain(&self.program.others);
        let Some(class) = classes.find(|c| c.name.path == name) else {
            return String::new();
        };
        let ty = crate::layout::data_name(&class.name);
        let mut branch = format!("if payload.is::<{ty}>() {{ ");
        branch += &format!(
            "let error = std::rc::Rc::into_inner(payload.downcast::<{ty}>().unwrap()).unwrap(); "
        );
        let mut args = vec![];

        for (at, field) in class.fields.iter().enumerate() {
            let path = crate::layout::field_path(self.program, name, &field.name);
            let arg = format!("field{at}");

            if matches!(field.ty, crate::types::Type::List(_)) {
                branch +=
                    &format!("let {arg} = carnelian_std::shared::Deliver::deliver(error.{path}); ");
                args.push(format!("{arg}()"));
            } else {
                branch += &format!("let {arg} = error.{path}; ");
                args.push(arg);
            }
        }

        let args = args.join(", ");
        branch + &format!("return Box::new(move || {family}::wrap({ty}::new({args}))); }} ")
    }

    /// Recreates the error on the thread handling it, before any conversion to a parent.
    pub(super) fn receive_error(&self, call: Expr) -> Expr {
        call.method("map_err", vec![Expr::name("|receive| receive()")])
    }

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
            [one] if one == crate::imports::PANIC_ERROR => "Box<dyn std::any::Any + Send>".into(),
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
        Some(parse_error_of(&name)).filter(|there| there != "crn::ParseError")
    }

    /// What the worker can deliver at this particular failure site.
    fn carried(&self, site: &Line, waits: bool) -> String {
        let ty = self.row_error(site);
        if !waits && self.delivered(site) {
            format!("Box<dyn FnOnce() -> {ty} + Send>")
        } else {
            ty
        }
    }

    /// The error type of a row: the one of its only call, or an enum with a case for each.
    pub(super) fn row_errors(
        &mut self,
        sites: &[&Line],
        out: &mut Vec<StmtKind>,
        waits: bool,
    ) -> String {
        match sites {
            [] => return "std::convert::Infallible".into(),
            [one] => return self.carried(one, waits),
            _ => {}
        }

        let name = self.names.fresh("ItemError");
        let cases = sites
            .iter()
            .enumerate()
            .map(|(at, job)| {
                let case = format!("Call{}", at + 1);
                self.jobs.tags.insert(job.number, format!("{name}::{case}"));
                (case, self.carried(job, waits))
            })
            .collect();
        out.push(StmtKind::OneOf { name: name.clone(), cases, is_read: true });
        name
    }

    /// Opens the first failure at its original site after the other jobs finish.
    pub(super) fn several_rows(
        &mut self,
        sites: &[&'a Line],
        into: Slot,
        all: Expr,
        waits: bool,
    ) -> StmtKind {
        let value = self.kept(into, Expr::name("values"));
        let good = Arm { pattern: "Ok(values)".into(), guard: None, body: self.last(value) };
        let mut arms = vec![good];
        for &job in sites {
            let Step::Try { does, error, failed, .. } = &job.step else { continue };
            (self.span, self.number) = (job.span, job.number);
            let tag = self.jobs.tags.remove(&job.number).unwrap_or_default();
            let binding = self.names.of(*error).to_owned();
            let pattern = format!("Err({tag}({binding}))");
            self.note_raised(job, does, *error);

            let mut body = match failed.as_slice() {
                [Line { step: Step::Leave { to: Way::Stop, .. }, .. }] => {
                    let end = self.or_stops(does, *error, Expr::call("Err", Expr::name(&binding)));
                    self.last(end)
                }
                _ => self.lines(failed),
            };

            if !waits && self.delivered(job) {
                let function = Box::new(Expr::name(&binding));
                let value = Some(Expr::Invoke { function, args: vec![] });
                let kind = StmtKind::Let { mutable: false, name: binding.clone(), ty: None, value };
                body.insert(0, self.at_hand(kind));
            }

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
}
