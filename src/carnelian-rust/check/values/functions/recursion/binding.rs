//! The name of a local function while its body is being checked.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::check::checker::{Checker, Head};
use crate::program::{Closure, Expr, ExprKind, Role, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::{Signature, Taken, Type};

/// Names being defined and the private functions needed once checking is complete.
#[derive(Default)]
pub struct Recursive {
    pub(super) names: BTreeMap<usize, String>,
    pub(super) taken: HashSet<String>,
    pub(super) active: Vec<Definition>,
    pub(super) probe: Option<(usize, Vec<Expr>)>,
    pub(super) helpers: BTreeMap<usize, (tree::Function, Head, Vec<Expr>)>,
}

/// Reads of the function's name and of the environment enclosing it.
#[derive(Default)]
pub(super) struct Definition {
    pub var: VarId,
    found: usize,
    pub calls: BTreeSet<usize>,
    pub reads: BTreeMap<usize, String>,
    pub inputs: BTreeMap<String, Expr>,
    pub changes: BTreeSet<VarId>,
}

impl Checker {
    /// The binding of a local function and any callback diagnostics attached to it.
    pub(in crate::check::values::functions) fn finish_local(
        &mut self,
        one: &tree::Function,
        value: Expr,
        var: VarId,
    ) -> Vec<StmtKind> {
        let span = one.name.span;
        if let Some(missing) = self.callback_issues.get_mut(&span.start) {
            for issue in missing {
                issue.inner = Some(one.name.text.clone());
            }
        }

        self.hides(&one.name, (span.start, span.end), "def other_NAME(...):");
        self.name_var(&one.name, var);
        self.unknown_parameters(one, var);
        if one.is_async {
            vec![]
        } else {
            vec![StmtKind::Set { var, value, is_first: true }]
        }
    }

    /// Publishes helpers only for a finished reading of the surrounding function.
    pub fn with_local_functions<T>(&mut self, body: impl FnOnce(&mut Self) -> T) -> T {
        let mut earlier = std::mem::take(&mut self.recursive.helpers);
        let result = body(self);
        if !self.again && self.guessed.is_none() && self.recursive.probe.is_none() {
            earlier.append(&mut self.recursive.helpers);
        }
        self.recursive.helpers = earlier;
        result
    }

    /// Binds the provisional signature only inside a body that refers to its name.
    pub(in crate::check::values::functions) fn begin_local(
        &mut self,
        one: &tree::Function,
        params: &[(tree::Name, Taken)],
        gives: &Type,
        raises: &[String],
    ) -> Option<VarId> {
        let name = &one.name;
        if !one.is_async
            && (params.iter().any(|(p, _)| p.text == name.text) || !mentions(&one.body, &name.text))
        {
            return None;
        }

        let signature = Signature {
            takes: params.iter().map(|(_, taken)| taken.clone()).collect(),
            gives: gives.clone(),
            raises: raises.to_vec(),
            failure: self.callback_failure(raises, name.span),
        };
        let ty = Type::Function(Box::new(signature));
        let var = self.variable(&name.text, ty, Role::Local, name.span);
        self.name_var(name, var);
        self.recursive.active.push(Definition {
            var,
            found: self.found.len(),
            ..Definition::default()
        });
        Some(var)
    }

    /// Identifies a direct call by binding, even if another function has the same name.
    pub fn recursive_call(&mut self, name: &str, span: Span) -> Option<Expr> {
        let var = self.meaning(name)?.place.root()?;
        if self.vars[var].direct && self.sealed.is_none_or(|first| var >= first) {
            return Some(self.local(var, span));
        }
        let delayed = self.in_generator();
        let scope = self.recursive.active.last_mut()?;
        if var != scope.var || (!delayed && self.callback_site != Some(self.vars[var].site)) {
            return None;
        }

        scope.calls.insert(span.start);
        Some(self.local(var, span))
    }

    /// Keeps the original binding of each read and refuses a cycle through a stored callback.
    pub fn local_read(&mut self, place: &Expr, name: &str) -> bool {
        let Some(var) = place.root() else { return true };
        if self.was_sent(var, place.span) {
            return false;
        }

        if self.recursive.helpers.get(&self.vars[var].site).is_some_and(|(f, _, _)| f.is_async) {
            self.wrong_type(
                place.span,
                format!("`{name}` is async and cannot be stored"),
                "call it directly",
                format!("await {name}()"),
            );
            return false;
        }
        self.vars[var].direct = false;

        for scope in &mut self.recursive.active {
            if scope.var == var {
                let why = format!("`{name}` can only call itself directly");
                let write = format!("[{name}(x) for x in xs]");
                self.wrong_type(place.span, why, "call it for each item", write);
                return false;
            }

            if var < scope.var {
                scope.reads.insert(place.span.start, name.to_owned());
                scope.inputs.entry(name.to_owned()).or_insert_with(|| place.clone());
            }
        }
        true
    }

    /// Captures whose callers see changes through a hidden argument.
    pub fn changed_in_body(&mut self, var: VarId) {
        for scope in &mut self.recursive.active {
            if var < scope.var {
                scope.changes.insert(var);
            }
        }
    }

    /// An alias may call the function, but a later assignment cannot replace its recursive target.
    pub fn replacing_function(&mut self, name: &tree::Name) {
        let Some(binding) = self.meaning(&name.text) else { return };
        let Some(var) = binding.place.root() else { return };
        let one = &self.vars[var];

        if one.name == name.text && self.local_params.contains_key(&var) {
            let why =
                format!("`{}` has a local parameter list that cannot be replaced yet", name.text);
            self.wrong_type(
                name.span,
                why,
                "give the replacement another name",
                "other = ...".into(),
            );
            return;
        }

        let active = self.recursive.active.iter().any(|f| f.var == var);
        if one.name == name.text && (active || self.recursive.helpers.contains_key(&one.site)) {
            let why = format!("`{}` calls itself; bind the replacement to another name", one.name);
            self.wrong_type(name.span, why, "use another name", format!("other_{}", name.text));
        }
    }

    /// Replaces a recursive closure by a call to its body with the current environment.
    pub(in crate::check::values::functions) fn end_local(
        &mut self,
        one: &tree::Function,
        provisional: Option<VarId>,
        value: &mut Expr,
    ) -> VarId {
        let name = &one.name;
        let Some(var) = provisional else {
            return self.variable(&name.text, value.ty.clone(), Role::Local, name.span);
        };
        let Some(scope) = self.recursive.active.pop() else { return var };
        self.vars[var].ty = value.ty.clone();
        self.vars[var].is_lent = false;
        if one.is_async && !scope.calls.is_empty() {
            self.wrong(
                crate::diagnostics::Kind::Type,
                name.span,
                "an async function cannot call itself",
            );
            return var;
        }
        if !one.is_async && scope.calls.is_empty() || scope.found != self.found.len() {
            return var;
        }

        let (ExprKind::Closure(body), Type::Function(sig)) = (&mut value.kind, &value.ty) else {
            return var;
        };
        remove_self(body, var);
        if value.ty.has(&|ty| *ty == Type::Broken) {
            let why = format!("a recursive call needs the types of `{}`", name.text);
            self.wrong_type(
                name.span,
                why,
                "write the types",
                format!("def {}(n: int) -> int:", name.text),
            );
        } else {
            self.lift(one, scope, body, sig);
            self.vars[var].direct = true;
        }
        var
    }
}

/// The function is not part of its own environment.
fn remove_self(body: &mut Closure, var: VarId) {
    body.looks.retain(|read| read.root() != Some(var));
}

/// Whether a body might refer to its own definition, including through another function.
fn mentions(lines: &[tree::Stmt], name: &str) -> bool {
    lines.iter().any(|line| {
        let nested =
            matches!(&line.kind, tree::StmtKind::Function(one) if mentions(&one.body, name));
        nested
            || line.values().iter().any(|e| uses(e, name))
            || line.blocks().iter().any(|lines| mentions(lines, name))
    })
}

/// Whether an expression refers to this spelling.
fn uses(value: &tree::Expr, name: &str) -> bool {
    value.name() == Some(name) || value.children().iter().any(|v| uses(v, name))
}
