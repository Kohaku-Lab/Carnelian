//! What a function gives.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::PARSE;
use crate::lower::forms::{Expr, StmtKind};
use crate::lower::statements::block::apart;
use crate::lower::values::Hold;
use crate::program::{self, Exit, ExprKind, Rescue};
use crate::source::Span;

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
        span: Span,
    ) -> StmtKind {
        let place = match self.stands_alone {
            true => String::new(),
            false => {
                let (file, orig) = self.resolve_span(span);
                format!("{}:{}: ", file.name, file.place(orig.start).line)
            }
        };
        let escaped = |text: &str| text.replace('{', "{{").replace('}', "}}");

        let condition = Box::new(self.plain(condition));
        let (said, args) = match message.map(|message| (&message.kind, message)) {
            None => ("this does not hold".to_owned(), vec![]),
            Some((ExprKind::Text(text), _)) => (escaped(text), vec![]),
            Some((_, message)) => ("{}".to_owned(), vec![self.plain(message)]),
        };
        let template = escaped(&place) + &said;
        StmtKind::Value(Expr::Assert { condition, template, args })
    }

    /// Whether a value is a call that gives the errors of the function at hand, and nothing more is done to it.
    fn fails_alike(&self, value: &program::Expr) -> bool {
        let ExprKind::Handled { raises, how: Rescue::Pass, exit: Exit::Caller, .. } = &value.kind
        else {
            return false;
        };
        let [error] = raises.as_slice() else {
            return false;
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
