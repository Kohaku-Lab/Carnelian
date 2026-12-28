//! Any value.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::names::name;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, VarId};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A value, held in the way that costs nothing.
    pub fn value(&mut self, value: &program::Expr) -> Lowered {
        let (expr, rep) = match &value.kind {
            ExprKind::Int(number) => (Expr::Int(*number), Rep::Plain),
            ExprKind::Float(number) => (Expr::Float(*number), Rep::Plain),
            ExprKind::Bool(one) => (Expr::Bool(*one), Rep::Plain),
            ExprKind::Text(text) => (Expr::Text(text.clone()), Rep::Slice),
            ExprKind::Nothing => (Expr::name("None"), Rep::New),
            ExprKind::Some(inner) => (Expr::call("Some", self.owned(inner)), Rep::New),
            ExprKind::Known(inner) => self.known(inner, &value.ty),
            ExprKind::Local(var) => (Expr::Name(self.plan.rust(*var)), self.reps[*var]),
            ExprKind::Hold { var, value, body } => (self.hold(*var, value, body), Rep::New),

            ExprKind::ToFloat(inner) => (self.float_of(inner), Rep::Plain),
            ExprKind::Negate(_) | ExprKind::Arithmetic { .. } => {
                (self.arithmetic(value), Rep::Plain)
            }
            ExprKind::Field { of, name } => (self.field(of, name), Rep::Place),
            ExprKind::Index { of, at } => (self.index(of, at, value), Rep::Ref),
            ExprKind::Entry { of, key } => {
                let args = vec![self.read(of), self.key(key), self.line(value.span)];
                let entry = self.help(Helper::Entry, args);
                (if value.ty.is_plain() { entry.deref() } else { entry }, Rep::Ref)
            }

            ExprKind::Call { .. }
            | ExprKind::CallMethod { .. }
            | ExprKind::Rust(_)
            | ExprKind::Make { .. }
            | ExprKind::Lend(_)
            | ExprKind::Give(_)
            | ExprKind::Builtin { .. }
            | ExprKind::Method { .. } => self.called(value),
            _ => self.decision(value),
        };

        Lowered::new(expr, if value.ty.is_plain() { Rep::Plain } else { rep })
    }

    /// Something that is called.
    fn called(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Call { function, args } => (self.call(function, args), Rep::New),
            ExprKind::CallMethod { name, of, changes, args, .. } => {
                (self.call_method(name, of, *changes, args), Rep::New)
            }
            ExprKind::Rust(call) => self.rust_call(call, value.span),
            ExprKind::Make { class, args } => (self.make(class, args), Rep::New),
            ExprKind::Lend(place) => (self.lend(place), Rep::MutRef),
            ExprKind::Give(inner) => (self.owned(inner), Rep::New),

            ExprKind::Builtin { function, args } => self.builtin(*function, args, value.span),
            ExprKind::Method { method, of, args } => self.method(*method, of, args, value.span),
            _ => unreachable!("only calls come here"),
        }
    }

    /// A list, a dict or a text that is made.
    fn collection(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::List(items) => (self.items(items, &value.ty), Rep::New),
            ExprKind::Dict(entries) => (self.entries(entries, &value.ty), Rep::New),
            ExprKind::Slice { of, from, to } => {
                (self.slice(of, from.as_deref(), to.as_deref()), Rep::Slice)
            }
            ExprKind::Join { .. } => (self.joined(value), Rep::New),
            ExprKind::Repeat { of, times } => (self.repeated(of, times), Rep::New),
            ExprKind::Format(pieces) => (self.formatted(pieces), Rep::New),

            ExprKind::Comprehension(made) => (self.block_of(made), Rep::New),
            ExprKind::DictComprehension(made) => (self.dict_of(made), Rep::New),
            ExprKind::Test(test) => (self.test(test), Rep::Plain),
            ExprKind::Sort(sort) => (self.sort(sort, value.span), Rep::Plain),
            ExprKind::Sorted(sort) => (self.sorted(sort, value.span), Rep::New),
            _ => unreachable!("a program with a mistake is not lowered"),
        }
    }

    /// A value that depends on what is true, or on what can be had.
    fn decision(&mut self, value: &program::Expr) -> (Expr, Rep) {
        match &value.kind {
            ExprKind::Contains { of, item } => (self.contains(of, item), Rep::Plain),
            ExprKind::Truth(inner) => (self.truth(inner), Rep::Plain),
            ExprKind::IsNone { of, is_not } => {
                let method = if *is_not { "is_some" } else { "is_none" };
                (self.plain(of).method(method, vec![]), Rep::Plain)
            }
            ExprKind::Not(inner) => (self.plain(inner).turned(), Rep::Plain),
            ExprKind::Logic { op, left, right } => {
                let (left, right) = (self.plain(left), self.plain(right));
                (Expr::binary(left, Sign::Logic(*op), right), Rep::Plain)
            }

            ExprKind::Compare { op, left, right } => (self.compared(*op, left, right), Rep::Plain),
            ExprKind::Choice { condition, yes, no } => {
                let (condition, yes) = match self.yes_if_some(condition, yes) {
                    Some(asked) => asked,
                    None => (self.plain(condition), self.owned(yes)),
                };
                let (condition, yes) = (Box::new(condition), Box::new(yes));
                let no = Box::new(self.owned(no));
                (Expr::Choose { condition, yes, no }, Rep::New)
            }

            ExprKind::Handled { call, raises, how } => {
                (self.handled(call, raises, how, value.span), Rep::New)
            }
            ExprKind::Leave(how) => (self.leave(how, value.span), Rep::New),
            _ => self.collection(value),
        }
    }

    /// A value that can be kept.
    pub fn owned(&mut self, value: &program::Expr) -> Expr {
        if let ExprKind::Method { method: Method::Get, of, args } = &value.kind {
            if args.len() == 1 && !value.ty.is_plain() {
                return self.found_copy(of, &args[0]);
            }
        }
        let made = self.value(value);

        // A variable that is not needed again can be given away.
        match made.rep == Rep::Place && self.plan.is_last(value) {
            true => made.expr,
            false => made.owned(&value.ty),
        }
    }

    /// A value that is only looked at.
    pub fn read(&mut self, value: &program::Expr) -> Expr {
        if let (Type::Maybe(inner), false) = (&value.ty, value.ty.is_plain()) {
            return self.read_maybe(value, inner);
        }
        self.value(value).read()
    }

    /// A value as it comes.
    pub fn plain(&mut self, value: &program::Expr) -> Expr {
        self.value(value).expr
    }

    /// `{ let var = value; body }`.
    fn hold(&mut self, var: VarId, value: &program::Expr, body: &program::Expr) -> Expr {
        let (span, name) = (value.span, self.plan.rust(var));
        let kind = StmtKind::Let { mutable: false, name, ty: None, value: Some(self.owned(value)) };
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
        Expr::Line((!self.stands_alone).then(|| self.file.place(span.start).line))
    }
}
