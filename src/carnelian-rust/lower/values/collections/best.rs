//! `min` and `max`.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::stepped::is_shared;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::builtins::Function;
use crate::types::Type;

impl Lowerer<'_> {
    /// `min(...)` or `max(...)`.
    pub(crate) fn best(
        &mut self,
        function: Function,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        let is_list = args.len() == 1;
        let ty = match &args[0].ty {
            Type::List(item) if is_list => (**item).clone(),
            ty => ty.clone(),
        };

        // Rust has a function for two ints.
        if let (Type::Int, false) = (&ty, is_list) {
            let method = if function == Function::Min { "min" } else { "max" };
            let args = args.iter().map(|arg| (self.plan.ints.is_settled(arg), self.plain(arg)));
            let best = args.reduce(|best, next| (true, better(method, best, next)));
            return (best.map_or(Expr::Unit, |(_, best)| best), Rep::Plain);
        }

        let streamed = match args {
            [program::Expr { kind: ExprKind::Comprehension(made), .. }]
                if ty == Type::Float || Self::simple_order(&ty) =>
            {
                Some(made)
            }
            _ => None,
        };
        let closure = self.best_order(function, &ty, span, streamed.is_some());
        if let Some(made) = streamed {
            return self.winner(made, closure, span);
        }

        let shared = program::by_steps() && is_shared(&ty);
        let all = if is_list {
            self.read(&args[0])
        } else {
            let items = args.iter().map(|arg| match ty.is_plain() {
                true => self.plain(arg),
                false if shared => self.owned(arg),
                false => self.read_exactly(arg),
            });
            Expr::Array(items.collect()).borrow()
        };

        let first = self.help(Helper::First, vec![all, self.line(span), closure]);
        match (ty.is_plain(), is_list || shared) {
            (true, _) => (first.deref(), Rep::Plain),
            (false, true) => (first, Rep::Ref),
            (false, false) if ty.is_slice() => (first.deref(), Rep::Slice),
            (false, false) => (first.deref(), Rep::Ref),
        }
    }

    /// The order in which a minimum or maximum comes first.
    fn best_order(&mut self, function: Function, ty: &Type, span: Span, streamed: bool) -> Expr {
        let (a, b) = (self.plan.free("a"), self.plan.free("b"));
        let rep = if ty.is_plain() { Rep::Plain } else { Rep::Ref };
        let [left, right] = [&a, &b].map(|one| Lowered::new(Expr::name(one), rep));
        let (first, second) = if function == Function::Min { (left, right) } else { (right, left) };
        let order = if streamed && *ty == Type::Float {
            first.expr.method("partial_cmp", vec![second.expr.borrow()])
        } else {
            self.compare(&first, &second, ty, span)
        };

        let params = [a, b].map(|name| if ty.is_plain() { format!("&{name}") } else { name });
        Expr::Closure { params: params.to_vec(), value: Box::new(order) }
    }
}

/// The smaller or the larger of two ints, each with whether Rust can call a method of it.
pub fn better(method: &str, one: (bool, Expr), other: (bool, Expr)) -> Expr {
    let does_nothing = matches!(one.1, Expr::Int(_) | Expr::Name(_));
    match (one, other) {
        ((true, one), (_, other)) => one.method(method, vec![other]),
        ((_, one), (true, other)) if does_nothing => other.method(method, vec![one]),
        ((_, one), (_, other)) => {
            Expr::Call { function: format!("i64::{method}"), args: vec![one, other] }
        }
    }
}
