//! Return values that do not depend on the function being defined.

use crate::check::checker::Checker;
use crate::check::values::common;
use crate::program::{Expr, ExprKind, VarId};
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Establishes a result type before checking the recursive calls.
    pub(in crate::check::values::functions) fn local_result(
        &mut self,
        one: &tree::Function,
        said: Option<Type>,
        pending: Option<VarId>,
    ) -> Type {
        if let Some(ty) = said {
            return ty;
        }
        let Some(var) = pending else { return self.first_given(&one.body) };
        let values = self.base_cases(one);
        let mut result = Type::None;
        if !values.is_empty() {
            let known: Vec<_> = values.into_iter().filter(|v| !broken(v)).collect();
            result = common(&known).unwrap_or(Type::Broken);
            if result == Type::None || result == Type::Broken {
                let why = format!("the result of `{}` depends on itself", one.name.text);
                self.wrong_type(one.name.span, why, "give a result type", "-> int".to_owned());
                result = Type::Broken;
            }
        }

        if let Type::Function(sig) = &mut self.vars[var].ty {
            sig.gives = result.clone();
        }
        result
    }

    /// Collects return values in this scope alone. The second reading checks the inferred type.
    fn base_cases(&mut self, one: &tree::Function) -> Vec<Expr> {
        let (found, vars) = (self.found.len(), self.vars.len());
        let (state, names) = (self.state.clone(), self.names.clone());
        let site = one.name.span.start;
        let outer = self.recursive.probe.replace((site, Vec::new()));
        self.gives = Type::Broken;
        self.with_local_functions(|checker| checker.block(&one.body));
        let cases = std::mem::replace(&mut self.recursive.probe, outer);

        self.found.truncate(found);
        self.vars.truncate(vars);
        (self.state, self.names) = (state, names);
        if let Some(scope) = self.recursive.active.last_mut() {
            scope.calls.clear();
            scope.reads.clear();
            scope.inputs.clear();
        }
        cases.map(|(_, values)| values).unwrap_or_default()
    }

    /// A branch of a return may provide a type even when the other branch is recursive.
    pub fn probing_return(&mut self, value: &tree::Expr) -> bool {
        let Some((site, _)) = self.recursive.probe.as_ref() else { return false };
        if Some(*site) != self.callback_site {
            return false;
        }
        if let tree::ExprKind::Choice { yes, no, condition } = &value.kind {
            self.supposing(condition, true, |c| c.probing_return(yes));
            self.supposing(condition, false, |c| c.probing_return(no));
            return true;
        }

        let mut read = self.value(value);
        let scope = self.recursive.active.last();
        if scope.is_some_and(|s| read.vars().contains(&s.var)) {
            read.ty = Type::Broken;
        }
        if let Some((_, values)) = &mut self.recursive.probe {
            values.push(read);
        }
        true
    }
}

/// A missing value can make a concrete return optional, but cannot supply its type.
fn broken(value: &Expr) -> bool {
    !matches!(value.kind, ExprKind::Nothing) && value.ty.has(&|ty| *ty == Type::Broken)
}
