//! Methods of ints, floats, and homogeneous tuples.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::values::{text, Rep};
use crate::program::{self, Comparison, ExprKind, Op};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A method of an int, a float, or a homogeneous tuple.
    pub(super) fn of_number_or_tuple(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::BitCount => {
                let abs = Expr::call("i64::unsigned_abs", self.plain(of));
                (abs.method("count_ones", vec![]).cast("i64"), Rep::Plain)
            }
            Method::BitLength => {
                let abs = Expr::call("i64::unsigned_abs", self.plain(of));
                let diff = Expr::binary(
                    Expr::Int(64),
                    Sign::Op(Op::Subtract),
                    abs.method("leading_zeros", vec![]),
                );
                (diff.cast("i64"), Rep::Plain)
            }
            Method::IsInteger => {
                let frac = Expr::call("f64::fract", self.plain(of));
                (
                    Expr::binary(frac, Sign::Comparison(Comparison::Equal), Expr::Float(0.0)),
                    Rep::Plain,
                )
            }
            _ => (self.of_tuple(method, of, args, span), Rep::Plain),
        }
    }

    /// `t.count(x)` or `t.index(x, start, end)` on a homogeneous tuple.
    fn of_tuple(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> Expr {
        let Type::Tuple(parts) = &of.ty else { unreachable!("only tuples reach here") };
        let (len, item_ty) = (parts.len(), &parts[0]);

        let needle = match item_ty {
            Type::Str => text(self.value(&args[0])).borrow(),
            Type::Bytes => self.read_exactly(&args[0]).borrow(),
            Type::Maybe(_) => self.owned(&args[0]).borrow().borrow(),
            ty if !ty.is_plain() => self.read(&args[0]).borrow(),
            _ => self.plain(&args[0]).borrow(),
        };

        let make_call = |lower: &mut Self, target: Expr| {
            let elems = (0..len)
                .map(|at| {
                    let field = Expr::Field { of: Box::new(target.clone()), name: at.to_string() };
                    match item_ty {
                        Type::Str => field.method("as_str", vec![]),
                        Type::Bytes => field.method("as_slice", vec![]),
                        ty if !ty.is_plain() => field.borrow(),
                        _ => field,
                    }
                })
                .collect();

            let slice = Expr::Array(elems).borrow();
            if method == Method::Count {
                return lower.help(Helper::ListCount, vec![slice, needle]);
            }
            let start = args.get(1).map_or(Expr::Int(0), |one| lower.plain(one));
            let end = args.get(2).map_or(Expr::name("i64::MAX"), |one| lower.plain(one));
            let line = lower.line(span);
            lower.help(Helper::ListIndex, vec![slice, needle, start, end, line])
        };

        if matches!(of.kind, ExprKind::Local(_)) {
            let target = self.plain(of);
            return make_call(self, target);
        }

        let name = self.plan.free("tuple");
        let bind = StmtKind::Let {
            mutable: false,
            name: name.clone(),
            ty: None,
            value: Some(self.plain(of)),
        };
        let call = make_call(self, Expr::Name(name));
        Expr::Block { body: vec![Stmt { kind: bind, span }], value: Box::new(call) }
    }
}
