//! What happens when a value cannot be had.

use crate::lower::declarations::Lowerer;
use crate::lower::errors::full_name;
use crate::lower::forms::{Expr, Helper};
use crate::program::{self, ExprKind, Rescue};
use crate::source::Span;

impl Lowerer<'_> {
    /// A call that may fail, and what happens then.
    pub fn handled(
        &mut self,
        call: &program::Expr,
        raises: &[String],
        how: &Rescue,
        span: Span,
    ) -> Expr {
        let made = self.plain(call);

        match how {
            Rescue::Pass => {
                match &call.kind {
                    ExprKind::Call { function, .. } => self.converts(function, raises),
                    ExprKind::CallMethod { class, name, .. } => {
                        self.converts(&full_name(name, Some(class)), raises);
                    }
                    _ => {}
                }
                Expr::Try(Box::new(made))
            }

            Rescue::Other(error) => {
                let cause = self.plan.free("cause");
                let because = vec![Expr::Name(cause.clone())];
                let value = Box::new(self.plain(error).method("because", because));
                let closure = Expr::Closure { params: vec![cause], value };
                Expr::Try(Box::new(made.method("map_err", vec![closure])))
            }
            Rescue::Stop => {
                let line = self.line(span);
                self.help(Helper::Stop, vec![made, line])
            }
        }
    }

    /// Goes away from where a value would stand.
    pub fn leave(&mut self, how: &Rescue, span: Span) -> Expr {
        match how {
            Rescue::Other(error) => Expr::Return(Box::new(self.failed(error))),
            Rescue::Pass | Rescue::Stop => {
                let line = self.line(span);
                self.help(Helper::Nothing, vec![line])
            }
        }
    }

    /// An error as the result of the function.
    pub fn failed(&mut self, error: &program::Expr) -> Expr {
        let error = self.plain(error);

        Expr::call(
            "Err",
            match self.raises_several {
                true => error.method("into", vec![]),
                false => error,
            },
        )
    }
}
