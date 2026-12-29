//! Functions that are values.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Stmt, StmtKind};
use crate::lower::names::{name, path};
use crate::lower::statements::end_without_return;
use crate::lower::types::{owned, read};
use crate::lower::values::Rep;
use crate::program::{self, Closure, ExprKind, VarId};
use crate::types::Type;

impl Lowerer<'_> {
    /// `|x: i64| value`, or one with lines.
    pub fn closure(&mut self, one: &Closure, stored: bool) -> Expr {
        // A function of a file only looks at what this one gets for good.
        let is_kept = |var: &VarId| self.reps[*var] == Rep::Place && !self.types[*var].is_plain();
        if let Some(function) = passed_on(one).filter(|_| !one.params.iter().any(is_kept)) {
            return Expr::Name(path(function, name));
        }

        // What leaves it does not leave the function around it.
        let (raises, result) = (self.raises.take(), self.result.take());
        let several = std::mem::take(&mut self.raises_several);
        let (tries, loops) = (std::mem::take(&mut self.tries), std::mem::take(&mut self.loops));
        let at_last = std::mem::take(&mut self.at_last);
        if let Some(error) = &one.raises {
            let error = self.error_type(error);
            self.result = Some(format!("Result<{}, {error}>", owned(&one.gives)));
            self.raises = Some(error);
        }

        let made = self.closure_body(one, stored);
        self.derefs.retain(|var| !one.params.contains(var));
        (self.raises, self.result, self.raises_several) = (raises, result, several);
        (self.tries, self.loops, self.at_last) = (tries, loops, at_last);
        made
    }

    /// The parameters and body, with an explicit return type for stored or parameterless closures.
    fn closure_body(&mut self, one: &Closure, stored: bool) -> Expr {
        let params = one.params.iter().zip(&one.opens);
        let params: Vec<String> = params.map(|(var, open)| self.param_in(*var, *open)).collect();
        let explicit =
            (stored || params.is_empty()) && one.gives != Type::None && one.raises.is_none();

        match &one.value {
            Some(value) if explicit => {
                let kind = StmtKind::Last(self.owned(value));
                let body = vec![Stmt { kind, span: value.span }];
                Expr::Function { params, gives: Some(owned(&one.gives)), body }
            }

            Some(value) => {
                let value = match one.gives {
                    Type::None if matches!(value.kind, ExprKind::Nothing) => Expr::Unit,
                    Type::None => self.plain(value),
                    _ => self.owned(value),
                };

                let value = match value {
                    value if one.raises.is_none() => value,
                    // What may fail in the same way is the result as it is.
                    Expr::Try(inner) => *inner,
                    value => self.well(value),
                };
                Expr::Closure { params, value: Box::new(value) }
            }

            None => {
                let mut body: Vec<Stmt> = self.block(&one.body);
                end_without_return(&mut body);
                let gives = (one.gives != Type::None).then(|| owned(&one.gives));
                Expr::Function { params, gives, body }
            }
        }
    }

    /// `name: type` for a parameter of such a function. Of an open type, even a small value is lent.
    fn param_in(&mut self, var: VarId, is_open: bool) -> String {
        let ty = self.types[var].clone();
        if is_open && ty.is_plain() {
            self.derefs.insert(var);
        }

        let written = match is_open && !matches!(ty, Type::Maybe(_)) {
            true => format!("&{}", owned(&ty)),
            false if self.reps[var] == Rep::Place => owned(&ty),
            false => read(&ty),
        };
        if is_open && ty.is_slice() {
            self.reps[var] = Rep::Ref;
        }
        let used = if self.plan.is_used(var) { "" } else { "_" };
        format!("{used}{}: {written}", self.plan.rust(var))
    }

    /// `f(args)`, where `f` is a value.
    pub fn call_value(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let args = args.iter().map(|arg| self.read(arg)).collect();
        match self.plain(of) {
            Expr::Name(function) => Expr::Call { function, args },
            of => Expr::Invoke { function: Box::new(of), args },
        }
    }
}

/// The function that a function only gives its parameters on to, if that takes them in the same way.
fn passed_on(one: &Closure) -> Option<&String> {
    let ExprKind::Call { function, args, .. } = &one.value.as_ref()?.kind else {
        return None;
    };
    let is_param = |(arg, var): (&program::Expr, &VarId)| matches!(arg.kind, ExprKind::Local(one) if one == *var);

    let is_same = args.len() == one.params.len() && args.iter().zip(&one.params).all(is_param);
    (is_same && !one.opens.contains(&true) && one.body.is_empty()).then_some(function)
}
