//! Methods of texts.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper};
use crate::lower::values::{text, Rep};
use crate::program;
use crate::source::Span;
use crate::types::builtins::Method;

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
            if let program::ExprKind::Comprehension(made) = &args[0].kind {
                return (self.join_texts(of, made, span), Rep::New);
            }
            let texts = self.looked_through(&args[0]);
            return (texts.method("join", vec![text(self.value(of))]), Rep::New);
        }

        match method {
            Method::Find | Method::Index | Method::Count => {
                (self.text_search(method, of, args, span), Rep::Plain)
            }
            Method::Ljust | Method::Rjust | Method::Center => {
                (self.text_pad(method, of, args, span), Rep::New)
            }
            Method::Zfill => {
                let given = vec![self.read(of), self.plain(&args[0])];
                (self.help(Helper::Zfill, given), Rep::New)
            }

            Method::SplitLines => {
                let of = self.read(of);
                let keep = args.first().map_or(Expr::Bool(false), |one| self.plain(one));
                (self.help(Helper::SplitLines, vec![of, keep]), Rep::New)
            }
            Method::IsDigit | Method::IsAlpha | Method::IsSpace => {
                let of = self.read(of);
                let helper = match method {
                    Method::IsDigit => Helper::IsDigit,
                    Method::IsAlpha => Helper::IsAlpha,
                    _ => Helper::IsSpace,
                };
                (self.help(helper, vec![of]), Rep::Plain)
            }

            Method::Title | Method::Capitalize => {
                let of = self.read(of);
                let helper =
                    if method == Method::Title { Helper::Title } else { Helper::Capitalize };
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

    /// `find`, `index`, or `count` on a text with optional start and end bounds.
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
            Method::Count => Helper::TextCount,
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

    /// The core text methods: `strip`, `split`, `chars`, `lower`, `upper`, `replace`, starts/ends.
    fn basic_text(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        let args: Vec<Expr> = args.iter().map(|arg| text(self.value(arg))).collect();
        match method {
            Method::Strip => {
                let of = self.read(of);
                (self.help(Helper::Strip, vec![of]), Rep::Slice)
            }

            Method::Split => {
                let mut all = vec![self.read(of)];
                let helper = match args.is_empty() {
                    true => Helper::SplitSpace,
                    false => {
                        all.extend(args);
                        all.push(self.line(span));
                        Helper::Split
                    }
                };
                (self.help(helper, all), Rep::New)
            }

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
