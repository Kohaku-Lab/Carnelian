//! Trimming, partitioning, and splitting methods of texts.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Stmt, StmtKind};
use crate::lower::values::{text, Rep};
use crate::program::{self, ExprKind};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `strip`, `lstrip`, or `rstrip`, with optional characters to remove.
    pub(super) fn text_trim(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
    ) -> (Expr, Rep) {
        if method == Method::Strip && args.is_empty() {
            let of = self.read(of);
            return (self.help(Helper::Strip, vec![of]), Rep::Slice);
        }

        let rust_method = match method {
            Method::Lstrip => "trim_start_matches",
            Method::Rstrip => "trim_end_matches",
            _ => "trim_matches",
        };
        let Some(chars) = args.first() else {
            let ws = Expr::Closure {
                params: vec!["one: char".to_owned()],
                value: Box::new(Expr::name(
                    "one.is_whitespace() || ('\\x1c'..='\\x1f').contains(&one)",
                )),
            };
            return (self.plain(of).method(rust_method, vec![ws]), Rep::Slice);
        };

        if matches!(chars.kind, ExprKind::Text(_) | ExprKind::Local(_)) {
            let one = self.plan.free("one");
            let pat = self.plain(chars).method("contains", vec![Expr::name(&one)]);
            let closure =
                Expr::Closure { params: vec![format!("{one}: char")], value: Box::new(pat) };
            return (self.plain(of).method(rust_method, vec![closure]), Rep::Slice);
        }

        let made = self.value(of);
        let name = self.plan.free("chars");
        let bind = StmtKind::Let {
            mutable: false,
            name: name.clone(),
            ty: None,
            value: Some(self.plain(chars)),
        };

        let pat = Expr::name(&name).method("contains", vec![Expr::name("one")]);
        let closure = Expr::Closure { params: vec!["one: char".to_owned()], value: Box::new(pat) };
        let trimmed = made.expr.method(rust_method, vec![closure]);
        let (value, rep) = match made.rep == Rep::New {
            true => (trimmed.method("to_owned", vec![]), Rep::New),
            false => (trimmed, Rep::Slice),
        };
        let body = vec![Stmt { kind: bind, span: chars.span }];
        (Expr::Block { body, value: Box::new(value) }, rep)
    }

    /// `text.partition(sep)` or `text.rpartition(sep)` using `split_once` / `rsplit_once`.
    pub(super) fn text_partition(
        &mut self,
        of: &program::Expr,
        sep: &program::Expr,
        from_right: bool,
        span: Span,
    ) -> Expr {
        let ExprKind::Text(literal) = &sep.kind else {
            let args =
                vec![self.read(of), text(self.value(sep)), Expr::Bool(from_right), self.line(span)];
            return self.help(Helper::Partition, args);
        };
        if literal.is_empty() {
            let args = vec![
                self.read(of),
                Expr::Text(String::new()),
                Expr::Bool(from_right),
                self.line(span),
            ];
            return self.help(Helper::Partition, args);
        }

        if matches!(of.kind, ExprKind::Text(_) | ExprKind::Local(_)) {
            let made = self.value(of);
            return split_once_expr(made.expr.clone(), text(made), literal, from_right);
        }

        let name = self.plan.free("text");
        let made = self.value(of);
        let as_str = match made.rep {
            Rep::Slice => Expr::Name(name.clone()),
            _ => Expr::Name(name.clone()).method("as_str", vec![]),
        };
        let bind =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(made.expr) };
        let value = split_once_expr(Expr::Name(name), as_str, literal, from_right);
        Expr::Block { body: vec![Stmt { kind: bind, span }], value: Box::new(value) }
    }

    /// `split` or `rsplit` with optional separator and maxsplit.
    pub(super) fn text_split(
        &mut self,
        of: &program::Expr,
        args: &[program::Expr],
        from_right: bool,
        span: Span,
    ) -> Expr {
        let of_ref = self.read(of);
        match args {
            [] => self.help(Helper::SplitSpace, vec![of_ref]),
            [arg] if matches!(arg.kind, ExprKind::Nothing) => {
                self.help(Helper::SplitSpace, vec![of_ref])
            }
            [arg] => self.text_split_one(of_ref, arg, from_right, span),

            [sep, max] => {
                let between = match &sep.kind {
                    ExprKind::Nothing => Expr::name("None"),
                    ExprKind::Some(inner) => Expr::call("Some", text(self.value(inner))),
                    _ if sep.ty == Type::Str => Expr::call("Some", text(self.value(sep))),
                    _ => self.read(sep),
                };
                let max = self.plain(max);
                let given = vec![of_ref, between, max, Expr::Bool(from_right), self.line(span)];
                self.help(Helper::SplitN, given)
            }
            _ => unreachable!("split takes at most 2 arguments"),
        }
    }

    /// Single-argument `split(sep)` or `rsplit(sep)`.
    fn text_split_one(
        &mut self,
        of_ref: Expr,
        arg: &program::Expr,
        from_right: bool,
        span: Span,
    ) -> Expr {
        match &arg.kind {
            ExprKind::Some(inner) => self.text_split_one(of_ref, inner, from_right, span),
            _ if arg.ty == Type::Str && !from_right => {
                let sep = text(self.value(arg));
                self.help(Helper::Split, vec![of_ref, sep, self.line(span)])
            }
            _ if arg.ty == Type::Str => {
                let sep = Expr::call("Some", text(self.value(arg)));
                let given = vec![of_ref, sep, Expr::Int(-1), Expr::Bool(true), self.line(span)];
                self.help(Helper::SplitN, given)
            }

            _ => {
                let sep = self.read(arg);
                let given =
                    vec![of_ref, sep, Expr::Int(-1), Expr::Bool(from_right), self.line(span)];
                self.help(Helper::SplitN, given)
            }
        }
    }
}

/// Emits `target.split_once(sep)` / `target.rsplit_once(sep)` returning a 3-tuple.
fn split_once_expr(target: Expr, as_str: Expr, literal: &str, from_right: bool) -> Expr {
    let method = if from_right { "rsplit_once" } else { "split_once" };
    let owned = Expr::call("String::from", as_str);
    let empty = || Expr::name("String::new()");
    let fallback = match from_right {
        true => Expr::Tuple(vec![empty(), empty(), owned]),
        false => Expr::Tuple(vec![owned, empty(), empty()]),
    };

    let found = Expr::Tuple(vec![
        Expr::call("String::from", Expr::name("a")),
        Expr::call("String::from", Expr::Text(literal.to_owned())),
        Expr::call("String::from", Expr::name("b")),
    ]);
    let on_none = Expr::Closure { params: vec![], value: Box::new(fallback) };
    let on_some = Expr::Closure { params: vec!["(a, b)".to_owned()], value: Box::new(found) };
    target
        .method(method, vec![Expr::Text(literal.to_owned())])
        .method("map_or_else", vec![on_none, on_some])
}
