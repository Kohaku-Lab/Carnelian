//! Methods of bytes.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, Logic};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A method of bytes.
    pub(super) fn of_bytes(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Decode | Method::Hex => {
                let helper = if method == Method::Hex { Helper::Hex } else { Helper::Decode };
                let of = self.read(of);
                (self.help(helper, vec![of]), Rep::New)
            }
            Method::StartsWith | Method::EndsWith => {
                let name = if method == Method::StartsWith { "starts_with" } else { "ends_with" };
                let fix = self.read_exactly(&args[0]);
                (self.plain(of).method(name, vec![fix]), Rep::Plain)
            }

            Method::RemovePrefix | Method::RemoveSuffix => {
                self.bytes_remove_fix(of, &args[0], method == Method::RemoveSuffix, span)
            }
            Method::Upper => (self.plain(of).method("to_ascii_uppercase", vec![]), Rep::New),
            Method::Lower => (self.plain(of).method("to_ascii_lowercase", vec![]), Rep::New),
            Method::IsDigit | Method::IsSpace => {
                (self.bytes_check(of, method == Method::IsDigit, span), Rep::Plain)
            }

            Method::Join => {
                let parts = self.looked_through(&args[0]);
                let sep = self.read_exactly(of);
                (parts.method("join", vec![sep]), Rep::New)
            }
            Method::Strip | Method::Lstrip | Method::Rstrip => self.bytes_trim(method, of, args),
            Method::Find | Method::Rfind | Method::Index | Method::Rindex | Method::Count => {
                (self.bytes_search(method, of, args, span), Rep::Plain)
            }

            Method::Split => (self.bytes_split(of, args, span), Rep::New),
            Method::SplitLines => {
                let of = self.read(of);
                let keep = args.first().map_or(Expr::Bool(false), |one| self.plain(one));
                (self.help(Helper::BytesSplitLines, vec![of, keep]), Rep::New)
            }
            Method::Replace => {
                let given = vec![self.read(of), self.read(&args[0]), self.read(&args[1])];
                (self.help(Helper::BytesReplace, given), Rep::New)
            }
            Method::Partition => {
                let given = vec![self.read(of), self.read(&args[0]), self.line(span)];
                (self.help(Helper::BytesPartition, given), Rep::New)
            }
            _ => unreachable!("every bytes method is handled"),
        }
    }

    /// `data.removeprefix(fix)` or `data.removesuffix(fix)` using `strip_prefix` / `strip_suffix`.
    fn bytes_remove_fix(
        &mut self,
        of: &program::Expr,
        fix: &program::Expr,
        from_right: bool,
        span: Span,
    ) -> (Expr, Rep) {
        let rust_method = if from_right { "strip_suffix" } else { "strip_prefix" };
        let fix_expr = self.read_exactly(fix);
        if matches!(of.kind, ExprKind::Bytes(_) | ExprKind::Local(_)) {
            let slice = self.read_exactly(of);
            let stripped = slice.clone().method(rust_method, vec![fix_expr]);
            return (stripped.method("unwrap_or", vec![slice]), Rep::Slice);
        }

        let name = self.plan.free("data");
        let made = self.value(of);
        let bind =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(made.expr) };
        let as_slice = match made.rep {
            Rep::Slice => Expr::Name(name),
            _ => Expr::Name(name).method("as_slice", vec![]),
        };

        let stripped = as_slice
            .clone()
            .method(rust_method, vec![fix_expr])
            .method("unwrap_or", vec![as_slice]);
        let (value, rep) = match made.rep == Rep::New {
            true => (Expr::call("Vec::from", stripped), Rep::New),
            false => (stripped, Rep::Slice),
        };
        (Expr::Block { body: vec![Stmt { kind: bind, span }], value: Box::new(value) }, rep)
    }

    /// `data.isdigit()` or `data.isspace()` using slice iterators directly.
    fn bytes_check(&mut self, of: &program::Expr, is_digit: bool, span: Span) -> Expr {
        let check = |target: Expr| {
            let non_empty = target.clone().method("is_empty", vec![]).turned();
            let pred = match is_digit {
                true => Expr::name("u8::is_ascii_digit"),
                false => Expr::Closure {
                    params: vec!["b".to_owned()],
                    value: Box::new(Expr::name("matches!(*b, b' ' | b'\\t'..=b'\\r')")),
                },
            };
            let all = target.method("iter", vec![]).method("all", vec![pred]);
            Expr::binary(non_empty, Sign::Logic(Logic::And), all)
        };

        if matches!(of.kind, ExprKind::Bytes(_) | ExprKind::Local(_)) {
            return check(self.plain(of));
        }

        let name = self.plan.free("data");
        let bind = StmtKind::Let {
            mutable: false,
            name: name.clone(),
            ty: None,
            value: Some(self.plain(of)),
        };
        Expr::Block {
            body: vec![Stmt { kind: bind, span }],
            value: Box::new(check(Expr::Name(name))),
        }
    }

    /// `data.strip()`, `data.lstrip()`, or `data.rstrip()` with optional bytes to remove.
    fn bytes_trim(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
    ) -> (Expr, Rep) {
        let of = self.read(of);
        let chars = match args.first() {
            Some(arg) => Expr::call("Some", self.read_exactly(arg)),
            None => Expr::name("None"),
        };
        let left = Expr::Bool(method != Method::Rstrip);
        let right = Expr::Bool(method != Method::Lstrip);
        (self.help(Helper::BytesStrip, vec![of, chars, left, right]), Rep::Slice)
    }

    /// `find`, `rfind`, `index`, `rindex`, or `count` on bytes.
    fn bytes_search(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> Expr {
        let of = self.read(of);
        let sub = self.read(&args[0]);
        let start = args.get(1).map_or(Expr::Int(0), |one| self.plain(one));
        let end = args.get(2).map_or(Expr::name("i64::MAX"), |one| self.plain(one));

        if method == Method::Count {
            return self.help(Helper::BytesCount, vec![of, sub, start, end]);
        }

        let from_right = Expr::Bool(matches!(method, Method::Rfind | Method::Rindex));
        let mut given = vec![of, sub, start, end, from_right];
        let helper = match method {
            Method::Find | Method::Rfind => Helper::BytesFind,
            _ => {
                given.push(self.line(span));
                Helper::BytesIndex
            }
        };
        self.help(helper, given)
    }

    /// `data.split(sep, maxsplit)`.
    fn bytes_split(&mut self, of: &program::Expr, args: &[program::Expr], span: Span) -> Expr {
        let of = self.read(of);
        let between = match args.first() {
            None => Expr::name("None"),
            Some(arg) if matches!(arg.kind, ExprKind::Nothing) => Expr::name("None"),
            Some(arg) => match &arg.kind {
                ExprKind::Some(inner) => Expr::call("Some", self.read_exactly(inner)),
                _ if arg.ty == Type::Bytes => Expr::call("Some", self.read_exactly(arg)),
                _ => self.read(arg),
            },
        };
        let max = args.get(1).map_or(Expr::Int(-1), |one| self.plain(one));
        self.help(Helper::BytesSplit, vec![of, between, max, self.line(span)])
    }
}
