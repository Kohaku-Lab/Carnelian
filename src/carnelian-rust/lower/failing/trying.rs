//! `try`: a block that an error leaves with itself, and what happens with it then.

use crate::lower::declarations::Lowerer;
use crate::lower::failing::at_once::{keeps_nothing, OneCall};
use crate::lower::failing::exits::case_name;
use crate::lower::failing::{AtLast, Trying};
use crate::lower::forms::{Arm, Expr, Helper, Stmt, StmtKind};
use crate::lower::values::Rep;
use crate::program::{self, Handler, Try};
use crate::source::Span;

/// The type for one of several errors, when an `except` is for all of them.
const ANY: &str = "Box<dyn std::error::Error + Send + Sync>";

impl Lowerer<'_> {
    /// The lines for a `try`.
    pub fn trying(&mut self, one: &Try, span: Span) -> Vec<StmtKind> {
        if one.finally.is_empty() {
            return self.tried(one, span);
        }

        // The way out leads through the lines behind `finally`.
        let is_over = ends(&one.body) && one.handlers.iter().all(|handler| ends(&handler.body));
        let mut ways = one.handlers.iter().map(|handler| &handler.body).chain([&one.body]);
        let gives_first = !is_over && ways.any(|lines| self.gives_first(lines));
        let is_left = is_over || gives_first;
        let label = format!("left{}", one.number);

        self.at_last.push(AtLast {
            label: label.clone(),
            lines: one.finally.clone(),
            loops: self.loops.len(),
            tries: self.tries.len(),
            is_left,
        });

        self.blocks += 1;
        let tried = self.tried(one, span);
        self.blocks -= 1;
        self.at_last.pop();
        let mut body: Vec<Stmt> = tried.into_iter().map(|kind| Stmt { kind, span }).collect();

        // Only what is left early has a result to give afterwards.
        let is_early = body.iter().any(|line| line.leaves(&label));
        if is_over && !is_early {
            return body.into_iter().map(|line| line.kind).collect();
        }

        let finally = self.block(&one.finally).into_iter().map(|line| line.kind);
        if !is_early {
            return body.into_iter().map(|line| line.kind).chain(finally).collect();
        }
        let finally: Vec<StmtKind> = finally.collect();
        if !gives_first {
            return self.left_early(label, body, finally, is_left, span);
        }

        // Only the way without a result leads on, so that Rust sees the values which that one gives.
        let after = format!("after{}", one.number);
        let on = StmtKind::Value(Expr::Leave { label: after.clone(), value: None });
        body.extend(finally.into_iter().chain([on]).map(|kind| Stmt { kind, span }));

        self.blocks += 1;
        let finally = self.block(&one.finally).into_iter().map(|line| line.kind).collect();
        let lines = self.left_early(label, body, finally, is_left, span);
        self.around(after, lines, span)
    }

    /// The lines for a `try` that something leaves early, by way of those behind `finally`.
    fn left_early(
        &mut self,
        label: String,
        body: Vec<Stmt>,
        finally: Vec<StmtKind>,
        is_left: bool,
        span: Span,
    ) -> Vec<StmtKind> {
        let name = self.plan.fresh("left");
        let result = self.result.clone().unwrap_or("()".to_owned());
        let (ty, end) = match is_left {
            true => (result, None),
            false => (format!("Option<{result}>"), Some(Box::new(Expr::name("None")))),
        };
        let value = Some(Expr::Labelled { label, body, end });
        let first = StmtKind::Let { mutable: false, name: name.clone(), ty: Some(ty), value };
        let mut lines: Vec<StmtKind> = std::iter::once(first).chain(finally).collect();

        let given = if is_left { Expr::name(&name) } else { Expr::Name("given".to_owned()) };
        let leaves = self.go(given);

        lines.push(match is_left {
            true => leaves,
            false => StmtKind::If {
                condition: Expr::IsSome {
                    name: "given".to_owned(),
                    value: Box::new(Expr::Name(name)),
                },
                body: vec![Stmt { kind: leaves, span }],
                otherwise: Vec::new(),
            },
        });
        lines
    }

    /// The same without what stands behind `finally`.
    fn tried(&mut self, one: &Try, span: Span) -> Vec<StmtKind> {
        if one.handlers.is_empty() {
            return self.block(&one.body).into_iter().map(|line| line.kind).collect();
        }

        let handlers: Vec<(Vec<String>, bool)> =
            one.handlers.iter().map(|one| (one.errors.clone(), one.is_one)).collect();
        let types = (handlers.len() > 1).then(|| self.failed_type(one.number, &handlers));

        // Rust sees that a variable has its value when only that way leads around the `except`.
        let gives_first = !ends(&one.body) && self.gives_first(&one.body);
        let done = gives_first.then(|| format!("done{}", one.number));
        self.blocks += usize::from(gives_first);

        // The lines, which give the error when there is one.
        let is_left = gives_first || ends(&one.body);
        self.tries.push(Trying { number: one.number, handlers, is_left });
        self.blocks += 1;
        let mut body = self.block(&one.body);
        self.blocks -= 1;
        self.tries.pop();
        if let Some(label) = done.clone() {
            let kind = StmtKind::Value(Expr::Leave { label, value: None });
            body.push(Stmt { kind, span });
        }

        let label = format!("tried{}", one.number);
        let end = (!is_left).then(|| Box::new(Expr::name("None")));
        let lines = self.with_handlers(one, types, Expr::Labelled { label, body, end }, span);
        match done {
            Some(done) => self.around(done, lines, span),
            None => lines,
        }
    }

    /// The lines that take the error of a `try`, and those behind each `except`.
    fn with_handlers(
        &mut self,
        one: &Try,
        types: Option<StmtKind>,
        tried: Expr,
        span: Span,
    ) -> Vec<StmtKind> {
        let mut lines: Vec<StmtKind> = types.into_iter().collect();
        let is_left = matches!(tried, Expr::Labelled { end: None, .. });
        if let ([only], false) = (one.handlers.as_slice(), self.gives_first(&one.body)) {
            let is_simple = only.is_one && keeps_nothing(&one.body);
            if let Some(call) = is_simple.then(|| OneCall::of(&tried)).flatten() {
                let (error, body) = self.handler(only, span);
                return vec![call.matched(&error, body)];
            }
        }

        let name = self.plan.fresh("failed");
        let value = Some(tried);
        if is_left && one.handlers.len() == 1 {
            let ty = (!one.handlers[0].is_one).then(|| ANY.to_owned());
            let (name, body) = self.handler(&one.handlers[0], span);
            lines.push(StmtKind::Let { mutable: false, name, ty, value });
            lines.extend(body.into_iter().map(|line| line.kind));
            return lines;
        }

        let ty = match one.handlers.as_slice() {
            [only] if !only.is_one => Some(format!("Option<{ANY}>")),
            _ => None,
        };
        lines.push(StmtKind::Let { mutable: false, name: name.clone(), ty, value });

        let then = self.then(one, Expr::Name(name), is_left, span);
        if let (StmtKind::Match { arms, .. }, Some(StmtKind::OneOf { is_read, .. })) =
            (&then, lines.first_mut())
        {
            *is_read = !arms.iter().any(|arm| arm.pattern.contains("(_)"));
        }
        lines.push(then);
        lines
    }

    /// Whether lines give a variable its first value, which has one behind them.
    fn gives_first(&self, lines: &[program::Stmt]) -> bool {
        lines.iter().any(|line| match &line.kind {
            program::StmtKind::Set { var, .. } => self.unset.contains(var),
            _ => line.blocks().into_iter().any(|lines| self.gives_first(lines)),
        })
    }

    /// The same lines in a block, which something leaves by its label.
    fn around(&mut self, label: String, lines: Vec<StmtKind>, span: Span) -> Vec<StmtKind> {
        self.blocks -= 1;
        let body = lines.into_iter().map(|kind| Stmt { kind, span }).collect();
        vec![StmtKind::Value(Expr::Labelled { label, body, end: None })]
    }

    /// What happens after the lines, by the error that `subject` holds. Where they never come to their end
    /// there always is one.
    fn then(&mut self, one: &Try, subject: Expr, is_left: bool, span: Span) -> StmtKind {
        let mut arms = Vec::new();
        for handler in &one.handlers {
            let (pattern, body) = self.handler(handler, span);
            let pattern = match one.handlers.len() {
                1 => pattern,
                _ => format!("Failed{}::{}({pattern})", one.number, case_name(&handler.errors)),
            };
            let pattern = if is_left { pattern } else { format!("Some({pattern})") };
            arms.push(Arm { pattern, guard: None, body });
        }

        match arms.len() {
            1 if !is_left => {
                let arm = arms.remove(0);
                let condition = match arm.pattern.as_str() {
                    "Some(_)" => subject.method("is_some", vec![]),
                    _ => Expr::IsLet { pattern: arm.pattern, value: Box::new(subject) },
                };
                StmtKind::If { condition, body: arm.body, otherwise: Vec::new() }
            }

            _ => {
                if !is_left {
                    let pattern = "None".to_owned();
                    arms.insert(0, Arm { pattern, guard: None, body: Vec::new() });
                }
                StmtKind::Match { takes: None, subject, arms, at: None }
            }
        }
    }

    /// `enum Failed { ... }`, with a case for each `except`.
    fn failed_type(&mut self, number: usize, handlers: &[(Vec<String>, bool)]) -> StmtKind {
        let cases = handlers.iter().map(|(errors, is_one)| {
            let ty = match (is_one, errors.as_slice()) {
                (true, [only]) if only == "ParseError" => {
                    self.needs(Helper::ParseError);
                    "crn::ParseError".to_owned()
                }
                (true, [only]) => self.error_type(only),
                _ => ANY.to_owned(),
            };
            (case_name(errors), ty)
        });
        StmtKind::OneOf { name: format!("Failed{number}"), cases: cases.collect(), is_read: true }
    }

    /// The pattern for the error of an `except`, and its lines.
    fn handler(&mut self, handler: &Handler, span: Span) -> (String, Vec<Stmt>) {
        let is_used = handler.var.is_some_and(|(var, _)| self.plan.is_used(var));
        let goes_on = needs_cause(&handler.body);
        let own = handler.var.filter(|(_, is_text)| !is_text);

        // The error itself, and its text where only that is known of it.
        let name = match own {
            Some((var, _)) => self.plan.rust(var),
            None => self.plan.fresh("cause"),
        };

        let mut lines = Vec::new();
        if let Some((var, is_text)) = handler.var {
            self.reps[var] = Rep::Place;
            if is_text && is_used {
                let value = Some(Expr::name(&name).method("to_string", vec![]));
                let (mutable, name) = (self.plan.changes(var), self.plan.rust(var));
                let kind = StmtKind::Let { mutable, name, ty: None, value };
                lines.push(Stmt { kind, span });
            }
        }

        self.causes.push(name.clone());
        lines.extend(self.block(&handler.body));
        self.causes.pop();

        let pattern = if is_used || goes_on { name } else { "_".to_owned() };
        (pattern, lines)
    }
}

/// Whether nothing comes to the end of these lines.
fn ends(lines: &[program::Stmt]) -> bool {
    lines.iter().any(program::Stmt::ends_block)
}

/// Whether lines of an `except` let its error go on, or make it the cause of another.
fn needs_cause(lines: &[program::Stmt]) -> bool {
    lines.iter().any(|line| match &line.kind {
        program::StmtKind::Raise { has_cause: true, .. } | program::StmtKind::Again { .. } => true,
        program::StmtKind::Try(one) => needs_cause(&one.body) || needs_cause(&one.finally),
        _ => line.blocks().into_iter().any(needs_cause),
    })
}
