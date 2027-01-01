//! A local function used where a fixed callback supplies only its leading parameters.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Passing, Role, Stmt, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::Type;

impl Checker {
    /// Bind a lambda's omitted parameters inside a callback of known arity.
    pub(in crate::check::values::functions) fn callback_defaults(
        &mut self,
        lambda: &tree::Lambda,
        wanted: Option<&Type>,
        span: Span,
    ) -> (ExprKind, Type) {
        let Some(Type::Function(wanted)) = wanted else {
            self.wrong(Kind::Type, span, "give this lambda a name or say its callback type");
            return self.broken();
        };
        let n = wanted.takes.len();
        let positional = lambda.params.iter().take_while(|p| p.passing == Passing::Either).count();
        if n > positional || lambda.params[n..].iter().any(|p| p.default.is_none()) {
            self.wrong(Kind::Type,span,"these parameters do not fit the callback; give the lambda a name and call it directly");
            return self.broken();
        }

        let (params, before) = self.local_parameters(&lambda.params);
        let given = lambda.params.iter().map(|p| p.name.clone()).zip(wanted.takes.iter().cloned());
        let given: Vec<_> = given.collect();
        let (mut kind, ty) = self.closure(&given, &wanted.raises, span, |checker| {
            let mut lines = Vec::new();
            for (p, param) in lambda.params.iter().zip(params).skip(n) {
                let Some(default) = param.default else { continue };
                let var = checker.variable(&param.name, param.ty, Role::Local, p.name.span);
                checker.holds_on(var, &default.value);
                checker.name_var(&p.name, var);
                let kind = StmtKind::Set { var, value: default.value, is_first: true };
                lines.push(Stmt { kind, span: p.name.span });
            }

            let body = checker.value_as(&lambda.value, Some(&wanted.gives));
            let gives = body.ty.clone();
            (lines, Some(body), gives)
        });
        for set in before.into_iter().rev() {
            let StmtKind::Set { var, value, .. } = set else { continue };
            let body = Box::new(Expr { kind, ty: ty.clone(), span });
            kind = ExprKind::Hold { var, value: Box::new(value), body };
        }
        (kind, ty)
    }
}
