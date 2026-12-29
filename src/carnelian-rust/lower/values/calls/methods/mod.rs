//! Methods of the language.

mod bytes;
mod collections;
mod numbers;
mod text_parts;
mod texts;

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Why};
use crate::lower::values::calls::functions::block;
use crate::lower::values::{look_inside, text, Lowered, Rep};
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `of.method(args)`.
    pub fn method(
        &mut self,
        call: &program::Expr,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        if matches!(of.ty, Type::Dict(..)) {
            return self.of_dict(call, method, of, args, span);
        }
        if matches!(of.ty, Type::Set(_)) {
            return self.of_set(method, of, args, span);
        }
        if of.ty == Type::Bytes {
            return self.of_bytes(method, of, args, span);
        }
        if matches!(of.ty, Type::Int | Type::Float | Type::Tuple(_)) {
            return self.of_number_or_tuple(method, of, args, span);
        }

        match method {
            Method::Append => {
                let item = self.put_in(of, &args[0]);
                (self.changed(of, args, "push", vec![item]), Rep::New)
            }

            Method::Remove => {
                let given = vec![self.list_item_ref(&args[0]), self.line(span)];
                (self.taken(Helper::ListRemove, of, args, given), Rep::New)
            }
            Method::Copy | Method::Index | Method::Count if matches!(of.ty, Type::List(_)) => {
                self.of_list_read(method, of, args, span)
            }

            Method::Clear => (self.changed(of, args, "clear", vec![]), Rep::New),
            Method::Reverse => (self.changed(of, args, "reverse", vec![]), Rep::New),
            Method::Extend => (self.extended(of, args), Rep::New),
            _ => self.taken_or_read(method, of, args, span),
        }
    }

    /// A method that a helper does, or one that only looks.
    fn taken_or_read(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Insert => {
                let given = vec![self.plain(&args[0]), self.put_in(of, &args[1])];
                (self.taken(Helper::Insert, of, args, given), Rep::New)
            }
            Method::Pop => {
                let at = args.first().map_or(Expr::Int(-1), |at| self.plain(at));
                let given = vec![at, self.line(span)];
                (self.taken(Helper::Pop, of, args, given), Rep::New)
            }

            Method::Encode => {
                let bytes = text(self.value(of)).method("as_bytes", vec![]);
                (bytes.method("to_vec", vec![]), Rep::New)
            }
            _ => self.of_text(method, of, args, span),
        }
    }

    /// `of.method(given)`, which changes `of`. `args` is what the program gives.
    pub(super) fn changed(
        &mut self,
        of: &program::Expr,
        args: &[program::Expr],
        method: &str,
        given: Vec<Expr>,
    ) -> Expr {
        let args: Vec<&program::Expr> = args.iter().collect();
        let (lines, given) = self.before(of, &args, given, of.is_direct());

        let of = self.place(of).expr;
        block(lines, of.method(method, given))
    }

    /// `helper(of, given)`, which changes `of`.
    pub(super) fn taken(
        &mut self,
        helper: Helper,
        of: &program::Expr,
        args: &[program::Expr],
        given: Vec<Expr>,
    ) -> Expr {
        let args: Vec<&program::Expr> = args.iter().collect();
        let (lines, given) = self.before(of, &args, given, false);

        let of = self.lend(of);
        block(lines, self.help_with(helper, of, given))
    }

    /// A call of a helper with one argument and others.
    fn help_with(&mut self, helper: Helper, first: Expr, others: Vec<Expr>) -> Expr {
        self.help(helper, std::iter::once(first).chain(others).collect())
    }

    /// `of.extend(more)`.
    fn extended(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let more = &args[0];
        if self.plan.gathers(of) {
            let more = self.each_lent(more);
            return self.changed(of, args, "extend", vec![more]);
        }

        let is_same = of.root().is_some_and(|root| more.vars().contains(&root));
        let made = self.value(more);
        if made.rep != Rep::New {
            self.note_because(more, Why::Together);
        }

        let (method, more) = match made.rep {
            Rep::New => ("extend", made.expr),
            _ if is_same => ("extend", made.owned(&more.ty)),
            _ => ("extend_from_slice", made.read()),
        };
        self.changed(of, args, method, vec![more])
    }

    /// `of.get(key)`.
    pub(super) fn found(&mut self, of: &program::Expr, key: &program::Expr) -> Expr {
        let found = self.plain(of).method("get", vec![self.key(key)]);
        let Type::Dict(_, value) = &of.ty else {
            unreachable!("only a dict has a value for a key");
        };

        match &**value {
            Type::Maybe(inner) if inner.is_plain() => {
                found.method("copied", vec![]).method("flatten", vec![])
            }
            Type::Maybe(inner) => {
                let one = self.plan.free("one");
                let value = Box::new(look_inside(Expr::Name(one.clone()), inner));
                found.method("and_then", vec![Expr::Closure { params: vec![one], value }])
            }

            ty if ty.is_plain() => found.method("copied", vec![]),
            Type::Str => found.method("map", vec![Expr::name("String::as_str")]),
            Type::List(_) | Type::Bytes => found.method("map", vec![Expr::name("Vec::as_slice")]),
            _ => found,
        }
    }

    /// `of.get(key)`, to be kept.
    pub fn found_copy(&mut self, of: &program::Expr, key: &program::Expr) -> Expr {
        let copy = self.plain(of).method("get", vec![self.key(key)]).method("cloned", vec![]);
        match &of.ty {
            Type::Dict(_, value) if matches!(**value, Type::Maybe(_)) => {
                copy.method("flatten", vec![])
            }
            _ => copy,
        }
    }

    /// Read-only list methods: `copy`, `index`, and `count`.
    fn of_list_read(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Copy => {
                self.clones += 1;
                (self.plain(of).method("to_vec", vec![]), Rep::New)
            }

            Method::Index => {
                let of = self.read(of);
                let item = self.list_item_ref(&args[0]);
                let start = args.get(1).map_or(Expr::Int(0), |one| self.plain(one));
                let end = args.get(2).map_or(Expr::name("i64::MAX"), |one| self.plain(one));
                let line = self.line(span);
                (self.help(Helper::ListIndex, vec![of, item, start, end, line]), Rep::Plain)
            }

            _ => {
                let of = self.read(of);
                let item = self.list_item_ref(&args[0]);
                (self.help(Helper::ListCount, vec![of, item]), Rep::Plain)
            }
        }
    }

    /// A reference to an item to compare against elements of a list.
    fn list_item_ref(&mut self, item: &program::Expr) -> Expr {
        match item.ty {
            Type::Str => text(self.value(item)),
            Type::Bytes => self.read_exactly(item),
            Type::Maybe(_) => self.owned(item).borrow(),
            ref ty if !ty.is_plain() => self.read(item),
            _ => self.plain(item).borrow(),
        }
    }

    /// `of.get(key)` or `of.get(key, default)` when the caller needs an owned value.
    pub fn owned_get(&mut self, value: &program::Expr) -> Option<Expr> {
        let ExprKind::Method { method: Method::Get, of, args } = &value.kind else {
            return None;
        };
        if value.ty.is_plain() {
            return None;
        }
        self.note_found(value, args.len());
        Some(match args.as_slice() {
            [key] => self.found_copy(of, key),
            [key, default] => self.get_copy(of, key, default),
            _ => unreachable!("dict.get takes one or two arguments"),
        })
    }

    /// `of.get(key, default)`, as an owned value.
    pub(super) fn get_copy(
        &mut self,
        of: &program::Expr,
        key: &program::Expr,
        default: &program::Expr,
    ) -> Expr {
        let value = self.plain(of).method("get", vec![self.key(key)]);
        let copy = if default.ty.is_plain() { "copied" } else { "cloned" };
        let default = self.owned(default);
        value.method(copy, vec![]).method("unwrap_or", vec![default])
    }
}

/// Completes a borrowed `d.get(k)` fallback using a non-temporary `fallback`.
pub(super) fn borrowed_get(value: Expr, fallback: Lowered, ty: &Type) -> (Expr, Rep) {
    match ty {
        Type::Str => {
            let mapped = value.method("map", vec![Expr::name("String::as_str")]);
            (mapped.method("unwrap_or", vec![text(fallback)]), Rep::Slice)
        }

        Type::List(_) | Type::Bytes => {
            let slice = match fallback.rep {
                Rep::Slice => fallback.expr,
                _ => fallback.expr.method("as_slice", vec![]),
            };
            let mapped = value.method("map", vec![Expr::name("Vec::as_slice")]);
            (mapped.method("unwrap_or", vec![slice]), Rep::Slice)
        }
        _ => (value.method("unwrap_or", vec![fallback.seen()]), Rep::Ref),
    }
}
