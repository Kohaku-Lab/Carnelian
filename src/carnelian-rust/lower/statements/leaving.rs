//! What a function gives.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::PARSE;
use crate::lower::forms::{Expr, Helper, Sign, StmtKind};
use crate::lower::statements::block::apart;
use crate::lower::values::{sized, Hold};
use crate::program::{self, Comparison, Exit, ExprKind, Rescue};
use crate::source::Span;
use crate::types::Type;

impl Lowerer<'_> {
    /// `return value`.
    pub fn returned(&mut self, value: Option<&program::Expr>) -> Vec<StmtKind> {
        let Some(value) = value else {
            let given = self.raises.is_some().then(|| self.well(Expr::Unit));
            return vec![match (given, self.is_held()) {
                (given, false) => StmtKind::Return(given),
                (given, true) => self.go(given.unwrap_or(Expr::Unit)),
            }];
        };

        let is_the_result = self.fails_alike(value);
        let (mut lines, value) = match &value.kind {
            ExprKind::Comprehension(made) => {
                let out = self.plan.free("out");
                let hold = if self.lends.is_some() { Hold::Lent } else { Hold::Own };
                (self.build(made, &out, hold), Expr::Name(out))
            }
            _ if self.lends.is_some() => apart(self.lent(value)),
            _ => apart(self.owned(value)),
        };

        let value = match value {
            // What may fail in the same way is the result as it is.
            Expr::Try(made) if is_the_result => *made,
            value => self.well(value),
        };
        lines.push(self.go(value));
        lines
    }

    /// `assert!(condition)`, which says the line and the message of the program.
    pub fn asserted(
        &mut self,
        condition: &program::Expr,
        message: Option<&program::Expr>,
        show_values: bool,
        span: Span,
    ) -> StmtKind {
        let place = self.stop_at(span);
        let escaped = |text: &str| text.replace('{', "{{").replace('}', "}}");

        let (said, args) = match message.map(|message| (&message.kind, message)) {
            None => {
                let source = format!("assert {}", self.written(condition));
                if show_values {
                    if let Some(check) = self.check_pair(condition, &format!("{place}{source}")) {
                        return StmtKind::Value(check);
                    }
                }
                (escaped(&source), vec![])
            }

            Some((ExprKind::Text(text), _)) => (escaped(text), vec![]),
            Some((_, message)) => ("{}".to_owned(), vec![self.plain(message)]),
        };

        let condition = Box::new(self.plain(condition));
        let template = place + &said;
        StmtKind::Value(Expr::Assert { condition, template, args })
    }

    /// The source location at the start of a formatted stop message.
    pub fn stop_at(&self, span: Span) -> String {
        if self.stands_alone {
            return String::new();
        }
        let (file, orig) = self.resolve_span(span);
        let name = file.name.replace('{', "{{").replace('}', "}}");
        format!("{}:{}: ", name, file.place(orig.start).line)
    }

    /// Compare two values once, keeping them available for the diagnostic.
    fn check_pair(&mut self, condition: &program::Expr, line: &str) -> Option<Expr> {
        let (test, negate) = match &condition.kind {
            ExprKind::Not(inner) => (&inner.kind, true),
            kind => (kind, false),
        };

        let (a, b) = (Expr::name("a"), Expr::name("b"));
        let (left, right, check) = match test {
            ExprKind::Compare { op, left, right } => {
                let check = self.test_comparison(*op, &left.ty, &right.ty);
                (left.as_ref(), right.as_ref(), check)
            }
            ExprKind::CallMethod { name, of, args, .. } if name == "__eq__" => {
                let check = Expr::binary(a, Sign::Comparison(Comparison::Equal), b);
                (of.as_ref(), &args[0], check)
            }

            ExprKind::Contains { of, item } => {
                let check = match &of.ty {
                    Type::Str => b.method("contains", vec![a]),
                    Type::List(inner) if crate::lower::values::calls::has_bytes(inner) => {
                        b.method("contains", vec![a])
                    }
                    Type::List(inner) if inner.is_slice() => self.contains_slice(b, a, inner),
                    Type::List(inner) if **inner == item.ty => b.method("contains", vec![a]),

                    Type::Dict(..) => b.method("contains_key", vec![a]),
                    Type::Set(_) => b.method("contains", vec![a]),
                    _ => return None,
                };
                (item.as_ref(), of.as_ref(), check)
            }
            _ => return None,
        };

        let left_op = self.operand(left)?;
        let right_op = self.operand(right)?;
        let check = if negate { check.turned() } else { check };
        let params = vec!["a".to_owned(), "b".to_owned()];
        let check = Expr::Closure { params, value: Box::new(check) };
        let args = vec![left_op, right_op, check, Expr::Text(line.to_owned())];
        Some(self.help(Helper::Check, args))
    }

    /// A comparison on the two arguments of the assertion helper.
    fn test_comparison(&mut self, op: Comparison, left: &Type, right: &Type) -> Expr {
        let (a, b) = (Expr::name("a"), Expr::name("b"));
        let sign = Sign::Comparison(op);

        match (left, right) {
            (Type::BigInt, Type::Float) => Self::compare_big(sign, a, b.deref(), false),
            (Type::Float, Type::BigInt) => Self::compare_big(sign, a.deref(), b, true),

            (Type::Int, Type::Float) => {
                let order = self.help(Helper::Exact, vec![a.deref(), b.deref()]);
                Expr::binary(order, sign, Expr::Float(0.0))
            }
            (Type::Float, Type::Int) => {
                let order = self.help(Helper::Exact, vec![b.deref(), a.deref()]);
                Expr::binary(Expr::Float(0.0), sign, order)
            }

            (Type::Set(_), _) => Self::compare_sets(op, a, b),
            _ => Expr::binary(a, sign, b),
        }
    }

    /// A reference to a value in an assertion.
    fn operand(&mut self, value: &program::Expr) -> Option<Expr> {
        if crate::lower::values::calls::has_bytes(&value.ty) {
            return self.bytes_operand(value);
        }

        self.is_shown(&value.ty);
        Some(match &value.ty {
            ty if ty.is_plain() => sized(self.read(value)).borrow(),
            Type::Maybe(_) => self.owned(value).borrow(),
            _ => self.pointed(value).unwrap_or_else(|| self.read_exactly(value)),
        })
    }

    /// Whether a value is a call that gives the errors of the function at hand, and nothing more is done to it.
    fn fails_alike(&self, value: &program::Expr) -> bool {
        let ExprKind::Handled { raises, how, exit: Exit::Caller, .. } = &value.kind else {
            return false;
        };
        let error = match (how, raises.as_slice()) {
            (Rescue::Pass, [error]) => error,
            (Rescue::Other(error), _) => error.ty.key().unwrap_or_default(),
            _ => return false,
        };
        error != PARSE && !self.is_held() && self.raises == Some(self.error_type(error))
    }

    /// A value as the result of the function, which says that nothing failed if it could.
    pub fn well(&self, value: Expr) -> Expr {
        match self.raises {
            Some(_) => Expr::call("Ok", value),
            None => value,
        }
    }
}
