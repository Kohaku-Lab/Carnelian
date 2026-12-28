//! Any value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::names::name;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, VarId};
use crate::source::Span;

impl Lowerer<'_> {
    /// A value, held in the way that costs nothing.
    pub fn value(&mut self, value: &program::Expr) -> Lowered {
        let (expr, rep) = match &value.kind {
            ExprKind::Int(number) => (Expr::Int(*number), Rep::Plain),
            ExprKind::Float(number) => (Expr::Float(*number), Rep::Plain),
            ExprKind::Bool(one) => (Expr::Bool(*one), Rep::Plain),
            ExprKind::Text(text) => (Expr::Text(text.clone()), Rep::Slice),
            ExprKind::Local(var) => (Expr::Name(self.plan.rust(*var)), self.reps[*var]),
            ExprKind::Hold { var, value, body } => (self.hold(*var, value, body), Rep::New),

            ExprKind::ToFloat(inner) => (self.float_of(inner), Rep::Plain),
            ExprKind::Negate(_) | ExprKind::Arithmetic { .. } => {
                (self.arithmetic(value), Rep::Plain)
            }
            ExprKind::Call { function, args } => (self.call(function, args), Rep::New),
            ExprKind::Make { class, args } => (self.make(class, args), Rep::New),
            ExprKind::Field { of, name } => (self.field(of, name), Rep::Place),

            ExprKind::List(items) => (self.items(items, &value.ty), Rep::New),
            ExprKind::Index { of, at } => (self.index(of, at, value), Rep::Ref),
            ExprKind::Slice { of, from, to } => {
                (self.slice(of, from.as_deref(), to.as_deref()), Rep::Slice)
            }
            ExprKind::Comprehension(made) => (self.block(made), Rep::New),
            ExprKind::Sort(sort) => (self.sort(sort, value.span), Rep::Plain),
            _ => self.decision(value),
        };

        Lowered::new(expr, if value.ty.is_plain() { Rep::Plain } else { rep })
    }

    /// A value that depends on what is true, or on what can be had.
    fn decision(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Contains { of, item } => (self.contains(of, item), Rep::Plain),
            ExprKind::Truth(inner) => (self.truth(inner), Rep::Plain),
            ExprKind::Not(inner) => (self.plain(inner).turned(), Rep::Plain),
            ExprKind::Logic { op, left, right } => {
                let (left, right) = (self.plain(left), self.plain(right));
                (Expr::binary(left, Sign::Logic(*op), right), Rep::Plain)
            }

            ExprKind::Compare { op, left, right } => (self.compared(*op, left, right), Rep::Plain),
            ExprKind::Choice { condition, yes, no } => {
                let condition = Box::new(self.plain(condition));
                let (yes, no) = (Box::new(self.owned(yes)), Box::new(self.owned(no)));
                (Expr::Choose { condition, yes, no }, Rep::New)
            }

            ExprKind::Handled { call, raises, how } => {
                (self.handled(call, raises, how, value.span), Rep::New)
            }
            ExprKind::Leave(how) => (self.leave(how, value.span), Rep::New),
            ExprKind::Builtin { function, args } => {
                (self.builtin(*function, args, value.span), Rep::New)
            }
            ExprKind::Method { method, of, args } => self.method(*method, of, args),

            _ => unreachable!("a program with a mistake is not lowered"),
        }
    }

    /// A value that can be kept.
    pub fn owned(&mut self, value: &program::Expr) -> Expr {
        self.value(value).owned(&value.ty)
    }

    /// A value that is only looked at.
    pub fn read(&mut self, value: &program::Expr) -> Expr {
        self.value(value).read()
    }

    /// A value as it comes.
    pub fn plain(&mut self, value: &program::Expr) -> Expr {
        self.value(value).expr
    }

    /// A value that can be kept, from a name that is not needed again.
    pub fn moved(&mut self, value: &program::Expr) -> Expr {
        let made = self.value(value);

        match (&value.kind, made.rep) {
            (ExprKind::Local(_), Rep::Place) => made.expr,
            _ => made.owned(&value.ty),
        }
    }

    /// `{ let var = value; body }`.
    fn hold(&mut self, var: VarId, value: &program::Expr, body: &program::Expr) -> Expr {
        let (span, name) = (value.span, self.plan.rust(var));
        let kind = StmtKind::Let { mutable: false, name, value: self.owned(value) };
        let mut lines = vec![Stmt { kind, span }];

        // One block is enough for several values.
        let last = match self.owned(body) {
            Expr::Block { body, value } => {
                lines.extend(body);
                value
            }
            last => Box::new(last),
        };
        Expr::Block { body: lines, value: last }
    }

    /// `of.field`.
    fn field(&mut self, of: &program::Expr, field: &str) -> Expr {
        Expr::Field { of: Box::new(self.plain(of)), name: name(field) }
    }

    /// A call of a helper, which the file then needs.
    pub fn help(&mut self, helper: Helper, args: Vec<Expr>) -> Expr {
        self.needs(helper);
        Expr::Help { helper, args }
    }

    /// The number of the line at `span`, for a message.
    pub fn line(&self, span: Span) -> Expr {
        Expr::Int(self.file.place(span.start).line as i64)
    }
}
