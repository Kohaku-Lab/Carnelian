//! Methods of texts.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind};
use crate::lower::values::{text, Rep};
use crate::program::{self, ExprKind, Logic};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// A method of a text.
    pub(super) fn of_text(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        if method == Method::Join {
            if let ExprKind::Comprehension(made) = &args[0].kind {
                return (self.join_texts(of, made, span), Rep::New);
            }
            if matches!(&of.kind, ExprKind::Text(sep) if sep.is_empty()) {
                if let ExprKind::Slice { of: inner, from, to, step: None } = &args[0].kind {
                    if let ExprKind::Method { method: Method::Chars, of: text, .. } = &inner.kind {
                        if text.ty == Type::Str {
                            let (from, to) = self.ends(from.as_deref(), to.as_deref());
                            let args = vec![self.read(text), from, to];
                            return (self.help(Helper::TextSlice, args), Rep::Slice);
                        }
                    }
                }
            }
            if let ExprKind::Sorted(sort) = &args[0].kind {
                if sort.key.is_none() {
                    if let Some(refs) = self.sorted_refs(sort, args[0].span, true) {
                        return (refs.method("join", vec![text(self.value(of))]), Rep::New);
                    }
                }
            }
            let texts = self.looked_through(&args[0]);
            return (texts.method("join", vec![text(self.value(of))]), Rep::New);
        }

        match method {
            Method::Find | Method::Rfind | Method::Index | Method::Rindex | Method::Count => {
                (self.text_search(method, of, args, span), Rep::Plain)
            }
            Method::Ljust | Method::Rjust | Method::Center => {
                (self.text_pad(method, of, args, span), Rep::New)
            }
            Method::Zfill => {
                let given = vec![self.read(of), self.plain(&args[0])];
                (self.help(Helper::Zfill, given), Rep::New)
            }
            Method::ExpandTabs => {
                let of = self.read(of);
                let size = args.first().map_or(Expr::Int(8), |one| self.plain(one));
                (self.help(Helper::ExpandTabs, vec![of, size]), Rep::New)
            }

            Method::SplitLines => {
                let of = self.read(of);
                let keep = args.first().map_or(Expr::Bool(false), |one| self.plain(one));
                (self.help(Helper::SplitLines, vec![of, keep]), Rep::New)
            }
            Method::Partition | Method::Rpartition => {
                (self.text_partition(of, &args[0], method == Method::Rpartition, span), Rep::New)
            }
            Method::Strip | Method::Lstrip | Method::Rstrip => self.text_trim(method, of, args),

            Method::IsAlnum
            | Method::IsAscii
            | Method::IsUpper
            | Method::IsLower
            | Method::IsDigit
            | Method::IsAlpha
            | Method::IsSpace => (self.text_check(method, of, span), Rep::Plain),

            Method::Title | Method::Capitalize | Method::Casefold | Method::Swapcase => {
                let of = self.read(of);
                let helper = match method {
                    Method::Title => Helper::Title,
                    Method::Capitalize => Helper::Capitalize,
                    Method::Casefold => Helper::Casefold,
                    _ => Helper::Swapcase,
                };
                (self.help(helper, vec![of]), Rep::New)
            }

            Method::RemovePrefix | Method::RemoveSuffix => {
                let of = self.read(of);
                let fix = text(self.value(&args[0]));
                let helper = match method {
                    Method::RemovePrefix => Helper::RemovePrefix,
                    _ => Helper::RemoveSuffix,
                };
                (self.help(helper, vec![of, fix]), Rep::Slice)
            }
            _ => self.basic_text(method, of, args, span),
        }
    }

    /// Character-class predicates on a text.
    fn text_check(&mut self, method: Method, of: &program::Expr, span: Span) -> Expr {
        match method {
            Method::IsAlnum => self.text_isalnum(of, span),
            Method::IsAscii => self.plain(of).method("is_ascii", vec![]),
            Method::IsUpper | Method::IsLower => {
                let args = vec![self.read(of), Expr::Bool(method == Method::IsUpper)];
                self.help(Helper::IsCase, args)
            }

            _ => {
                let of = self.read(of);
                let helper = match method {
                    Method::IsDigit => Helper::IsDigit,
                    Method::IsAlpha => Helper::IsAlpha,
                    _ => Helper::IsSpace,
                };
                self.help(helper, vec![of])
            }
        }
    }

    /// `text.isalnum()` using Rust's `char::is_alphanumeric`.
    fn text_isalnum(&mut self, of: &program::Expr, span: Span) -> Expr {
        let check = |target: Expr| {
            let non_empty = target.clone().method("is_empty", vec![]).turned();
            let all = target
                .method("chars", vec![])
                .method("all", vec![Expr::name("char::is_alphanumeric")]);
            Expr::binary(non_empty, Sign::Logic(Logic::And), all)
        };
        if matches!(of.kind, ExprKind::Text(_) | ExprKind::Local(_)) {
            return check(self.plain(of));
        }

        let name = self.plan.free("text");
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

    /// `find`, `rfind`, `index`, `rindex`, or `count` on a text with optional start and end bounds.
    fn text_search(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> Expr {
        let of = self.read(of);
        let sub = text(self.value(&args[0]));
        let start = args.get(1).map_or(Expr::Int(0), |one| self.plain(one));
        let end = args.get(2).map_or(Expr::name("i64::MAX"), |one| self.plain(one));

        let mut given = vec![of, sub, start, end];
        let helper = match method {
            Method::Find => Helper::TextFind,
            Method::Rfind => Helper::TextRfind,
            Method::Count => Helper::TextCount,

            Method::Rindex => {
                given.push(self.line(span));
                Helper::TextRindex
            }
            _ => {
                given.push(self.line(span));
                Helper::TextIndex
            }
        };
        self.help(helper, given)
    }

    /// `ljust`, `rjust`, or `center` on a text with optional fill character.
    fn text_pad(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> Expr {
        let of = self.read(of);
        let width = self.plain(&args[0]);
        let fill =
            args.get(1).map_or_else(|| Expr::Text(" ".to_owned()), |one| text(self.value(one)));
        let helper = match method {
            Method::Ljust => Helper::Ljust,
            Method::Rjust => Helper::Rjust,
            _ => Helper::Center,
        };
        self.help(helper, vec![of, width, fill, self.line(span)])
    }

    /// The core text methods: `split`, `rsplit`, `chars`, `lower`, `upper`, `replace`, starts/ends.
    fn basic_text(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        if matches!(method, Method::Split | Method::Rsplit) {
            return (self.text_split(of, args, method == Method::Rsplit, span), Rep::New);
        }

        let args: Vec<Expr> = args.iter().map(|arg| text(self.value(arg))).collect();
        match method {
            Method::Chars => {
                let each = vec![Expr::name("String::from")];
                let chars = self.plain(of).method("chars", vec![]).method("map", each);
                (chars.method("collect::<Vec<String>>", vec![]), Rep::New)
            }

            Method::Lower => (self.plain(of).method("to_lowercase", vec![]), Rep::New),
            Method::Upper => (self.plain(of).method("to_uppercase", vec![]), Rep::New),
            Method::Replace => (self.plain(of).method("replace", args), Rep::New),
            Method::StartsWith => (self.plain(of).method("starts_with", args), Rep::Plain),
            Method::EndsWith => (self.plain(of).method("ends_with", args), Rep::Plain),
            _ => unreachable!("other methods have forms of their own"),
        }
    }
}
