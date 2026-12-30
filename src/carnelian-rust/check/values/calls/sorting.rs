//! `xs.sort(key=..., reverse=...)`.

use crate::check::checker::Checker;
use crate::check::sharing::Change;
use crate::diagnostics::Kind;
use crate::program::{Expr, ExprKind, Key, Sort, StmtKind, VarId};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

/// How a sort is written.
const FORM: &str = "xs.sort(key=lambda x: ..., reverse=True)";

impl Checker {
    /// A sort of the list `list`, which the program writes as `written`. `span` is where `sort`
    /// stands.
    pub fn sort(
        &mut self,
        list: Expr,
        written: &str,
        args: &[tree::Arg],
        span: Span,
    ) -> (ExprKind, Type) {
        if !self.need_place(&list) {
            self.not_called(args);
            return (ExprKind::Broken, Type::None);
        }

        let (sort, held) = self.order(list, args, span);
        self.key_leaves(&sort, written);
        self.change(&sort.list, Change::Itself, written, sort.list.span);
        self.sorted_value(sort, held, Type::None, span)
    }

    /// `sorted(xs, key=..., reverse=...)`.
    pub fn sorted(&mut self, args: &[tree::Arg], call: &tree::Expr) -> (ExprKind, Type) {
        let [tree::Arg { name: None, value }, args @ ..] = args else {
            let message = "`sorted` takes a list first".to_owned();
            let write = "sorted(xs, key=lambda x: ...)".to_owned();
            self.wrong_type(call.span, message, "how it is written", write);
            return self.not_called(args);
        };

        let list = self.as_list(value);
        let (sort, held) = self.order(list, args, call.span);
        let ty = Type::List(Box::new(sort.ty.clone()));
        self.sorted_value(sort, held, ty, call.span)
    }

    /// Evaluates the source before the key and direction, all outside the comparison function.
    fn sorted_value(
        &mut self,
        sort: Sort,
        held: Option<(VarId, Expr)>,
        ty: Type,
        span: Span,
    ) -> (ExprKind, Type) {
        let direction = sort
            .reverse
            .as_ref()
            .is_some_and(|r| !matches!(r.kind, ExprKind::Bool(_) | ExprKind::Local(_)));
        let keys = ty == Type::None && sort.key.as_ref().is_some_and(|k| k.value.may_act_or_stop());

        if (direction || keys || held.is_some()) && sort.list.may_act_or_stop() {
            if ty == Type::None
                && direction
                && held.is_none()
                && sort
                    .list
                    .root()
                    .is_some_and(|root| sort.reverse.as_ref().unwrap().vars().contains(&root))
            {
                return self.sort_reading_source(sort, span);
            }

            return self.once("items", sort.list, |c, list| {
                if let (Type::None, ExprKind::Local(var)) = (&ty, &list.kind) {
                    c.vars[*var].changes = true;
                }
                let (kind, ty) = c.direction(Sort { list, ..sort }, ty, span);
                wrap_held(Expr { kind, ty, span }, held)
            });
        }

        let (kind, ty) = self.direction(sort, ty, span);
        let wrapped = wrap_held(Expr { kind, ty, span }, held);
        (wrapped.kind, wrapped.ty)
    }

    /// A literal direction stays in the comparison. A computed one runs before it.
    fn direction(&mut self, mut sort: Sort, ty: Type, span: Span) -> (ExprKind, Type) {
        let make = if ty == Type::None { ExprKind::Sort } else { ExprKind::Sorted };
        if matches!(sort.reverse.as_ref().map(|r| &r.kind), None | Some(ExprKind::Bool(_))) {
            return (make(Box::new(sort)), ty);
        }

        self.once("descending", sort.reverse.take().unwrap(), |_, local| {
            sort.reverse = Some(local);
            Expr { kind: make(Box::new(sort)), ty, span }
        })
    }

    /// `rows[f()].sort(reverse=rows[0][0] > 0)` checks the target before reading rows again.
    fn sort_reading_source(&mut self, mut sort: Sort, span: Span) -> (ExprKind, Type) {
        let mut lines = Vec::new();
        sort.list = self.found_once(sort.list, &mut lines);
        let read = sort.list.clone();
        let (kind, ty) = self.once("target", read, |c, _| {
            let (kind, ty) = c.direction(sort, Type::None, span);
            Expr { kind, ty, span }
        });

        let mut body = Expr { kind, ty, span };
        for line in lines.into_iter().rev() {
            let StmtKind::Set { var, value, .. } = line else { unreachable!() };
            self.vars[var].changes = value.inserts_entry();
            let kind = ExprKind::Hold { var, value: Box::new(value), body: Box::new(body) };
            body = Expr { kind, ty: Type::None, span };
        }
        (body.kind, body.ty)
    }

    /// `min(xs, key=...)` or `max(xs, key=...)`: the first item of the list in that order. Of several that
    /// are equal the first one comes first in either.
    pub fn best_by(
        &mut self,
        function: Function,
        args: &[tree::Arg],
        call: &tree::Expr,
    ) -> (ExprKind, Type) {
        let (key, items) = args.split_last().expect("somebody saw the key");
        if items.is_empty() || items.iter().any(|item| item.name.is_some()) {
            let name = function.name();
            let message = format!("`{name}` takes a list or several values, and then the `key`");
            let write = format!("{name}(xs, key=lambda x: ...)");
            self.wrong_type(call.span, message, "how it is written", write);
            return self.not_called(args);
        }

        let list = match items {
            [list] => self.as_list(&list.value),
            _ => {
                let items = items.iter().map(|item| item.value.clone()).collect();
                self.value(&tree::Expr { kind: tree::ExprKind::List(items), span: call.span })
            }
        };
        let (mut sort, held) = self.order(list, std::slice::from_ref(key), call.span);
        let made = |kind, ty| Expr { kind, ty, span: call.span };
        sort.reverse = (function == Function::Max).then(|| made(ExprKind::Bool(true), Type::Bool));

        let ty = sort.ty.clone();
        let make_index = |sort: Sort| {
            let sorted = made(ExprKind::Sorted(Box::new(sort)), Type::List(Box::new(ty.clone())));
            let at = made(ExprKind::Int(0), Type::Int);
            made(ExprKind::Index { of: Box::new(sorted), at: Box::new(at) }, ty.clone())
        };

        if held.is_some() && sort.list.may_act_or_stop() {
            return self.once("items", sort.list, |_, list| {
                wrap_held(make_index(Sort { list, ..sort }), held)
            });
        }
        let result = wrap_held(make_index(sort), held);
        (result.kind, result.ty)
    }

    /// A list, what its order is, and any pre-evaluated key function expression.
    pub fn order(
        &mut self,
        list: Expr,
        args: &[tree::Arg],
        span: Span,
    ) -> (Sort, Option<(VarId, Expr)>) {
        let ty = self.need_list(&list, "this puts in order");

        let (key, reverse, held) = self.sort_args(args, &list, ty.held());
        self.key_only_looks(key.as_ref());
        if args.iter().all(|arg| is_named(arg, "reverse")) {
            self.need_order(&ty, span, "say what to compare");
        }

        (Sort { list, ty, key, reverse }, held)
    }

    /// The `key`, `reverse`, and any pre-evaluated key function of a sort.
    fn sort_args(
        &mut self,
        args: &[tree::Arg],
        list: &Expr,
        item: &Type,
    ) -> (Option<Key>, Option<Expr>, Option<(VarId, Expr)>) {
        let (mut key, mut reverse, mut held) = (None, None, None);

        for arg in args {
            if is_named(arg, "key") && key.is_none() {
                (key, held) = self.key(&arg.value, list, item);
            } else if is_named(arg, "reverse") && reverse.is_none() {
                reverse = Some(self.reverse(&arg.value));
            } else {
                let message = "`sort` takes one `key` and one `reverse`".to_owned();
                self.wrong_type(arg.value.span, message, "how it is written", FORM.to_owned());
            }
        }

        (key, reverse, held)
    }

    /// Whether the order is turned around.
    fn reverse(&mut self, value: &tree::Expr) -> Expr {
        self.expected(value, &Type::Bool, |given| {
            format!("`reverse` is True or False, and this is {given}")
        })
    }

    /// Checks that values of a type can be put in order.
    pub fn need_order(&mut self, ty: &Type, span: Span, means: &str) {
        if !self.has_order(ty) {
            let message = format!("{ty} has no order");
            self.wrong_type(span, message, means, "key=lambda x: ...".to_owned());
        }
    }

    /// Checks that a key changes nothing.
    fn key_only_looks(&mut self, key: Option<&Key>) {
        if let Some(Key { value, .. }) = key.filter(|key| !key.value.changed_vars().is_empty()) {
            let message = "a key only looks at the items, and this changes something";
            self.wrong(Kind::Type, value.span, message);
        }
    }

    /// Checks that a key does not look at the list while that is being sorted.
    fn key_leaves(&mut self, sort: &Sort, written: &str) {
        let Some((Key { value, .. }, root)) = sort.key.as_ref().zip(sort.list.root()) else {
            return;
        };

        let looks = value
            .vars()
            .into_iter()
            .any(|var| var == root || self.vars[var].looks_into.contains(&root));
        if looks {
            let message = format!("this looks at `{written}` while it is being sorted");
            self.wrong(Kind::Type, value.span, message);
        }
    }
}

/// Wraps `expr` in `Hold` when a key function expression was evaluated once up front.
pub(crate) fn wrap_held(expr: Expr, held: Option<(VarId, Expr)>) -> Expr {
    let Some((var, value)) = held else { return expr };
    let (ty, span) = (expr.ty.clone(), expr.span);
    Expr { kind: ExprKind::Hold { var, value: Box::new(value), body: Box::new(expr) }, ty, span }
}

/// Whether an argument is given under this name.
fn is_named(arg: &tree::Arg, name: &str) -> bool {
    arg.name.as_ref().is_some_and(|given| given.text == name)
}
