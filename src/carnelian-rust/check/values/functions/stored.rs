//! Which callbacks leave their defining scope and which values they can take along.

use std::collections::BTreeSet;

use crate::check::checker::Checker;
use crate::imports::Shape;
use crate::program::{Closure, Expr, ExprKind, Mode, Param, Role, Stmt, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

/// A local definition and a callback that is needed after this call.
#[derive(Default)]
struct Stored<'a> {
    definitions: Vec<(VarId, &'a Closure, Span)>,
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
    pub fn check_stored(&mut self, body: &[Stmt]) {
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
                if !stored.vars.contains(var) {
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
            let variable = &mut self.vars[var];
            variable.stored = true;
        }

        for &(closure, span) in &stored.captures {
            self.check_captures(closure, span, &stored);
        }
    }

    /// Rejects captured places whose later values a stored function would miss.
    fn check_captures(&mut self, closure: &Closure, span: Span, stored: &Stored) {
        for seen in &closure.looks {
            let Some(var) = seen.root() else { continue };
            if stored.moved.contains(&(span.start, var)) {
                continue;
            }
            let variable = &self.vars[var];
            let name = variable.name.clone();

            let scope = stored.loops.iter().filter(|around| {
                let inside = |site| around.start <= site && site < around.end;
                inside(variable.site) && inside(span.start)
            });
            let last = scope.map(|around| around.end).min().unwrap_or(usize::MAX);
            let later = self.vars.iter().any(|other| {
                variable.role != Role::Waiting
                    && other.name == name
                    && other.site > span.end
                    && other.site < last
                    && !matches!(other.role, Role::Item | Role::Waiting)
            });

            let safe = matches!(seen.ty, Type::Int | Type::Float | Type::Bool | Type::Sized(_))
                || matches!(seen.ty, Type::Str | Type::Bytes | Type::Function(_));

            let shared =
                matches!(seen.ty, Type::List(_) | Type::Set(_) | Type::Dict(..) | Type::Class(..));

            let rebound =
                stored.assignments.iter().any(|&(id, at)| id == var && span.end < at && at < last);

            if closure.yields && matches!(closure.gives, Type::Iterator(_)) {
                let changes = rebound || later || stored.rebound_in_loop(var, variable.site, span);
                self.generator_capture(var, changes, span);
                continue;
            }

            let changed = if shared { rebound } else { variable.changes };
            if changed || later || !(safe || shared) {
                self.capture_error(closure, span, var, safe || shared);
            }
        }
    }

    /// Offers a factory with the actual signature and the independent value it needs.
    fn capture_error(&mut self, closure: &Closure, span: Span, var: VarId, safe: bool) {
        let name = &self.vars[var].name;
        let message =
            format!("a stored function needs a value that stays the same, but looks at `{name}`");

        let args = closure.params.iter().map(|var| self.vars[*var].ty.to_string());
        let args = args.collect::<Vec<_>>().join(", ");
        let result = match &closure.gives {
            Type::None => String::new(),
            ty => format!(" -> {ty}"),
        };

        let parameter = match safe {
            true => format!("{name}: {}", self.vars[var].ty),
            false => {
                needed_part(closure, var).unwrap_or_else(|| format!("value: {}", closure.gives))
            }
        };
        let write = format!("def make({parameter}) -> ({args}){result}:");
        self.wrong_type(span, message, "give a function the value, and return this one", write);
    }
}

/// The non-changing field or item that the callback needs from an object.
fn needed_part(closure: &Closure, var: VarId) -> Option<String> {
    let mut part = None;
    let values = closure.body.iter().flat_map(Stmt::values).chain(closure.value.iter());

    for expr in values {
        expr.walk(&mut |one| {
            if one.root() == Some(var) && !one.ty.can_change() {
                match &one.kind {
                    ExprKind::Field { name, .. } => part = Some(format!("{name}: {}", one.ty)),
                    ExprKind::Index { .. } => part = Some(format!("item: {}", one.ty)),

                    _ => {}
                }
            }
        });
    }
    part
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
                        self.definitions.push((*var, one, value.span));
                    }
                    self.lines(&one.body);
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
            if let Some(i) = capture.root().filter(|_| matches!(capture.ty, Type::Rust(_))) {
                self.moved.insert((arg.span.start, i));
            }
        }
    }

    /// Distinguishes calling or lending a function from storing it.
    fn value(&mut self, value: &'a Expr, keeps: bool) {
        match &value.kind {
            ExprKind::Closure(one) => {
                if keeps || matches!(value.ty, Type::Iterator(_)) {
                    self.captures.push((one, value.span));
                }

                self.lines(&one.body);
                if let Some(value) = &one.value {
                    self.value(value, true);
                }
                return;
            }

            ExprKind::Rust(call) => {
                if let Some(of) = &call.of {
                    self.value(of, false);
                }

                for (arg, shape) in call.args.iter().zip(&call.takes) {
                    let retained = matches!(shape, Shape::Function(one) if one.bounds.is_static);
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

/// Whether a parameter occurs as data rather than the callee or a forwarded argument.
fn stored_by(lines: &[tree::Stmt], name: &str) -> bool {
    lines.iter().any(|line| {
        if let tree::StmtKind::Assign { value, .. } = &line.kind {
            if matches!(&value.kind, tree::ExprKind::Name(one) if one == name) {
                return false;
            }
        }
        let kept = line.values().into_iter().any(|value| as_data(value, name));
        kept || line.blocks().into_iter().any(|block| stored_by(block, name))
    })
}

/// A name used outside the callee position and ordinary forwarding.
fn as_data(value: &tree::Expr, name: &str) -> bool {
    match &value.kind {
        tree::ExprKind::Name(one) => one == name,

        tree::ExprKind::Call { args, callee } => {
            let method = matches!(callee.kind, tree::ExprKind::Attribute { .. });
            args.iter().any(|arg| {
                (method || !matches!(arg.value.kind, tree::ExprKind::Name(_)))
                    && as_data(&arg.value, name)
            })
        }
        _ => value.children().into_iter().any(|one| as_data(one, name)),
    }
}
