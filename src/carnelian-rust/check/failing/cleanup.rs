//! The errors of closing scopes while a wait is cancelled.

use crate::check::checker::{Checker, Cleanup, Head};
use crate::diagnostics::{Diagnostic, Kind};
use crate::program::{Exit, Expr, ExprKind, Program, Rescue, Source, Stmt, StmtKind};
use crate::source::Span;

impl Checker {
    /// Sends on the errors of closing each source of a walk.
    pub(super) fn close_source(&mut self, source: &Source) {
        match source {
            Source::Iter { of, fails: Some(f), .. } => {
                self.close_errors(f.exit, &f.errors, &f.how, of.span);
            }
            Source::Enumerate { of, .. } => self.close_source(of),
            Source::Applied(one) => self.close_source(&one.each.source),
            Source::Zip(parts, _) => parts.iter().for_each(|one| self.close_source(one)),
            _ => {}
        }
    }

    /// Sends on errors of closing that no handler in the cleanup catches.
    pub(super) fn close_errors(&mut self, exit: Exit, raises: &[String], how: &Rescue, span: Span) {
        let Exit::Try(number) = exit else { return };
        if !self.tries.iter().any(|one| one.number == number) {
            return;
        }

        match how {
            Rescue::Pass => raises.iter().for_each(|error| self.goes_on(error, span)),
            Rescue::Other(error) => self.goes_on(&error.name, span),
            Rescue::Stop => {}
        }
    }

    /// Notes them for every function that waits. Tells whether something new came to light.
    pub fn closing_errors(&mut self, program: &mut Program) -> bool {
        let mut changed = false;
        for (function, owner) in program.all_functions().filter(|(f, _)| f.is_async) {
            let mut errors = Cleanup::new();
            let mut closes = false;
            self.collect_cleanup(&function.body, &mut errors, &mut closes);

            let head = match owner {
                Some(class) => self.methods.get_mut(&(class.to_owned(), function.name.clone())),
                None => self.heads.get_mut(&function.name),
            };

            let Some(head) = head else { continue };
            changed |= closes && !head.closes_on_cancel;
            head.closes_on_cancel |= closes;
            let old = head.cleanup.len();
            head.cleanup.extend(errors);
            changed |= old != head.cleanup.len();
        }

        for (name, head) in &self.heads {
            if !head.cleanup.is_empty() {
                program.cleanup.insert(name.clone(), head.cleanup.keys().cloned().collect());
            }
        }

        for ((owner, name), head) in &self.methods {
            if !head.cleanup.is_empty() {
                program
                    .cleanup
                    .insert(format!("{owner}.{name}"), head.cleanup.keys().cloned().collect());
            }
        }
        program.needs.contexts |= !program.cleanup.is_empty();
        changed
    }

    /// The closing actions of a local function whose environment is lifted into parameters.
    pub fn local_cleanup(&self, body: &[Stmt], head: &mut Head) {
        self.collect_cleanup(body, &mut head.cleanup, &mut head.closes_on_cancel);
    }

    /// The waiting calls and the cleanups that enclose waits in this block.
    fn collect_cleanup(&self, lines: &[Stmt], errors: &mut Cleanup, closes: &mut bool) -> bool {
        let mut waits = false;
        for line in lines {
            if let StmtKind::Try(one) = &line.kind {
                let mut active = self.collect_cleanup(&one.body, errors, closes);
                for arm in &one.handlers {
                    active |= self.collect_cleanup(&arm.body, errors, closes);
                }

                if active {
                    *closes |= !one.finally.is_empty();
                    escaping(self, &one.finally, errors);
                }
                *closes |= crate::check::statements::every_value(&one.finally)
                    .into_iter()
                    .any(Expr::waits);
                waits |= active;
                continue;
            }

            for expr in line.values() {
                expr.walk(&mut |part| {
                    if let Some(head) = self.callee(part) {
                        waits = true;
                        *closes |= head.closes_on_cancel;
                        errors.extend(head.cleanup.clone());
                    }
                    if matches!(&part.kind, ExprKind::Rust(call) if call.is_async) {
                        waits = true;
                    }
                });
            }

            for block in line.blocks() {
                waits |= self.collect_cleanup(block, errors, closes);
            }
        }
        waits
    }

    /// The declaration of an awaited operation.
    fn callee(&self, value: &Expr) -> Option<&Head> {
        match &value.kind {
            ExprKind::Call { function, is_async: true, .. } => self.heads.get(function),
            ExprKind::CallMethod { class, name, is_async: true, .. } => {
                self.methods.get(&(class.clone(), name.clone()))
            }
            ExprKind::CallStatic(call) if call.is_async => {
                self.methods.get(&(call.class.clone(), call.name.clone()))
            }
            _ => None,
        }
    }

    /// Sends on those of the waits in one item of a comprehension.
    pub fn row_cleanup(&mut self, value: &Expr, span: Span) {
        let mut errors = Cleanup::new();
        let mut fails = false;
        value.walk(&mut |part| {
            fails |= matches!(part.kind, ExprKind::Handled { .. });
            if let Some(head) = self.callee(part) {
                errors.extend(head.cleanup.clone());
            }
        });
        if fails {
            self.group_exits(errors, span);
        }
    }

    /// Sends on those of the calls in a `together` block.
    pub fn group_cleanup(&mut self, lines: &[Stmt], span: Span) {
        let mut ordinary = Cleanup::new();
        escaping(self, lines, &mut ordinary);
        if ordinary.is_empty() {
            return;
        }

        let mut errors = Cleanup::new();
        self.collect_cleanup(lines, &mut errors, &mut false);
        self.group_exits(errors, span);
    }

    /// Sends errors to the handler around a group, and refuses those of a crate.
    fn group_exits(&mut self, errors: Cleanup, span: Span) {
        for (error, origin) in errors {
            if let Some((file, at)) = origin {
                let name = &self.own_source.name;
                let line = self.own_source.place(span.start).line;
                let why = format!(
                    "`{error}` cannot keep the error that cancels `together` at {name}:{line}"
                );
                let mut wrong = Diagnostic::new(Kind::Error, at, why);

                wrong.origin = Some(file);
                self.found.push(wrong.or("convert the cleanup error", "or raise CloseError(...)"));
            }
            self.exit_for(&[error], span);
        }
    }
}

/// The errors that leave these lines of a cleanup.
fn escaping(checker: &Checker, lines: &[Stmt], errors: &mut Cleanup) {
    for line in lines {
        for value in line.values() {
            value.walk(&mut |part| {
                let ExprKind::Handled { raises, how, .. } = &part.kind else { return };

                for name in passed_on(how, raises) {
                    let at = checker
                        .is_taken_error(&name)
                        .then(|| (checker.own_source.clone(), part.span));
                    errors.insert(name, at);
                }
            });
        }

        for block in line.blocks() {
            escaping(checker, block, errors);
        }
    }
}

/// The errors that go on when a call with the errors `raises` fails.
fn passed_on(how: &Rescue, raises: &[String]) -> Vec<String> {
    match how {
        Rescue::Pass => raises.to_vec(),
        Rescue::Other(error) => vec![error.name.clone()],
        Rescue::Stop => Vec::new(),
    }
}
