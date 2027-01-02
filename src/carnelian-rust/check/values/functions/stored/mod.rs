//! Which callbacks leave their defining scope and which values they can take along.

mod contents;
mod forwarding;

use std::collections::BTreeSet;

use self::forwarding::stored_by;

use crate::check::checker::Checker;
use crate::imports::Shape;
use crate::program::{Captured, Closure, Expr, ExprKind, Mode, Param, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// A local definition and a callback that is needed after this call.
#[derive(Default)]
struct Stored<'a> {
    definitions: Vec<(Option<VarId>, &'a Closure, Span)>,
    captures: Vec<(&'a Closure, Span)>,
    vars: BTreeSet<VarId>,
    loops: Vec<Span>,
    /// Writes to a name itself, not to the object it names.
    assignments: Vec<(VarId, usize)>,
    /// The captures taken at the creation of a once-only foreign callback.
    moved: BTreeSet<(usize, VarId)>,
}

impl Checker {
    /// Says that a function value cannot go to Python or come from there.
    pub fn bad_python_callback(&mut self, span: Span) {
        let message = "a function value cannot cross Python".to_owned();
        let write = "export run to python".to_owned();
        self.wrong_type(span, message, "export the function that calls it", write);
    }

    /// Checks that each callback that a function keeps, or gives in what it gives, can leave it.
    pub fn kept_callbacks(&mut self, function: &tree::Function, result: &Type, params: &[Param]) {
        let factory = result.has(&|one| matches!(one, Type::Function(_)));
        let maker = function.name.text == "__init__";

        for param in params {
            if !matches!(param.ty, Type::Function(_)) || param.mode != Mode::Read {
                continue;
            }
            if factory || maker || stored_by(&function.body, &param.name) {
                self.can_leave(&param.ty, function.name.span);
            }
        }
    }

    /// Marks closures that need an owned environment and checks their captures.
    pub fn check_stored(&mut self, body: &[Stmt]) -> Vec<Captured> {
        let mut stored = Stored::default();
        stored.lines(body);

        for (var, variable) in self.vars.iter().enumerate() {
            if matches!(variable.ty, Type::Function(_))
                && (variable.changes
                    || variable.role == Role::Param(Mode::Take)
                    || matches!(variable.role, Role::Item | Role::Waiting))
            {
                stored.vars.insert(var);
            }
        }

        // Each escaping closure also keeps the callbacks it calls.
        loop {
            let count = stored.vars.len();
            stored.definitions.retain(|(var, closure, span)| {
                if !var.is_some_and(|id| stored.vars.contains(&id)) {
                    return true;
                }
                stored.captures.push((closure, *span));
                false
            });

            for (closure, _) in &stored.captures {
                let callbacks =
                    closure.looks.iter().filter(|one| matches!(one.ty, Type::Function(_)));
                stored.vars.extend(callbacks.filter_map(Expr::root));
            }
            if count == stored.vars.len() {
                break;
            }
        }

        for &var in &stored.vars {
            self.vars[var].stored = true;
        }
        self.bindings_of(stored)
    }

    /// Which of these names might be replaced while a closure still refers to them.
    fn bindings_of(&mut self, stored: Stored) -> Vec<Captured> {
        let mut captures = Vec::new();
        for &(closure, at) in &stored.captures {
            self.check_captures(closure, at, &stored, None, &mut captures);
        }

        for &(local, closure, at) in &stored.definitions {
            self.check_captures(closure, at, &stored, Some(local), &mut captures);
        }
        captures
    }

    /// Check what a function can keep. Reachability of writes belongs to the graph of its steps.
    fn check_captures(
        &mut self,
        closure: &Closure,
        span: Span,
        stored: &Stored,
        candidate: Option<Option<VarId>>,
        captures: &mut Vec<Captured>,
    ) {
        for seen in &closure.looks {
            let Some(var) = seen.root() else { continue };
            if stored.moved.contains(&(span.start, var)) {
                continue;
            }

            if candidate.is_none() && closure.yields && matches!(closure.gives, Type::Iterator(_)) {
                self.generator_binding(var, span, stored);
                continue;
            }

            let factory = (!self.can_capture(&seen.ty)).then(|| self.factory(closure, var));
            if let (None, Some(write)) = (candidate, &factory) {
                let name = &self.vars[var].name;
                self.found.push(crate::check::capture_error(name, span, write.clone()));
            } else if factory.is_some()
                || self.vars[var].changes
                || self.gets_another(var, span.end..usize::MAX)
                || stored.assignments.iter().any(|&(id, _)| id == var)
            {
                captures.push(Captured { at: span, var, direct: candidate.flatten(), factory });
            }
        }
    }

    /// A generator keeps its own turn and can resume on a later turn of the enclosing loop.
    fn generator_binding(&mut self, var: VarId, span: Span, stored: &Stored) {
        let variable = &self.vars[var];
        let scope = stored.loops.iter().filter(|around| {
            let inside = |site| around.start <= site && site < around.end;
            inside(variable.site) && inside(span.start)
        });
        let last = scope.map(|around| around.end).min().unwrap_or(usize::MAX);
        let later = self.gets_another(var, span.end + 1..last);

        let rebound =
            stored.assignments.iter().any(|&(id, at)| id == var && span.end < at && at < last);

        let changes = rebound || later || stored.rebound_in_loop(var, variable.site, span);
        self.generator_capture(var, changes, span);
    }
}

impl<'a> Stored<'a> {
    /// An assignment before a capture is also a later assignment on the next turn.
    fn rebound_in_loop(&self, var: VarId, site: usize, span: Span) -> bool {
        self.loops.iter().any(|around| {
            site < around.start
                && around.start <= span.start
                && span.end <= around.end
                && self
                    .assignments
                    .iter()
                    .any(|&(id, at)| id == var && around.start <= at && at < span.start)
        })
    }

    /// Records the local definitions and the uses that keep a callback.
    fn lines(&mut self, lines: &'a [Stmt]) {
        for line in lines {
            if matches!(line.kind, StmtKind::For { .. } | StmtKind::While { .. }) {
                self.loops.push(line.span);
            }

            if let StmtKind::Set { var, value, is_first } = &line.kind {
                if !is_first {
                    self.assignments.push((*var, line.span.start));
                }

                if let ExprKind::Closure(one) = &value.kind {
                    if matches!(value.ty, Type::Iterator(_)) {
                        self.captures.push((one, value.span));
                    } else {
                        self.definitions.push((Some(*var), one, value.span));
                    }
                    self.closure(one);
                    continue;
                }

                if matches!(value.ty, Type::Function(_)) {
                    self.vars.insert(*var);
                }
            }

            for value in line.values() {
                self.value(value, true);
            }
            for block in line.blocks() {
                self.lines(block);
            }
        }
    }

    /// The Rust resources that leave at the creation of a direct callback.
    fn moved_inputs(&mut self, arg: &Expr) {
        let ExprKind::Closure(closure) = &arg.kind else { return };
        for capture in &closure.looks {
            if let Some(i) = capture
                .root()
                .filter(|_| matches!(capture.ty, Type::Rust(_)) || capture.ty.is_container())
            {
                self.moved.insert((arg.span.start, i));
            }
        }
    }

    /// A lambda's expression may create another callback, just like a local function's statements.
    fn closure(&mut self, one: &'a Closure) {
        self.lines(&one.body);
        if let Some(value) = &one.value {
            self.value(value, true);
        }
    }

    /// Distinguishes calling or lending a function from storing it.
    fn value(&mut self, value: &'a Expr, keeps: bool) {
        match &value.kind {
            ExprKind::Closure(one) => {
                if keeps || matches!(value.ty, Type::Iterator(_)) {
                    self.captures.push((one, value.span));
                } else {
                    self.definitions.push((None, one, value.span));
                }
                self.closure(one);
                return;
            }

            ExprKind::Rust(call) => {
                if let Some(of) = &call.of {
                    self.value(of, false);
                }

                for (i, (arg, shape)) in call.args.iter().zip(&call.takes).enumerate() {
                    let retained = call.keeps_callback(i + usize::from(call.of.is_some()));
                    let once = matches!(shape, Shape::Function(one) if one.bounds.kind == crate::imports::CallKind::FnOnce);
                    if retained && once {
                        self.moved_inputs(arg);
                    }
                    self.value(arg, retained);
                }
                return;
            }

            ExprKind::Local(var) if keeps && matches!(value.ty, Type::Function(_)) => {
                self.vars.insert(*var);
            }
            _ => {}
        }

        let lent = matches!(
            value.kind,
            ExprKind::Call { .. }
                | ExprKind::CallMethod { .. }
                | ExprKind::CallValue { .. }
                | ExprKind::Builtin { .. }
        );
        for inner in value.children() {
            self.value(inner, !lent);
        }
    }
}
