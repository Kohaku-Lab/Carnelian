//! Methods of the language.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Why};
use crate::lower::values::calls::functions::block;
use crate::lower::values::{look_inside, text, Rep};
use crate::program;
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `of.method(args)`.
    pub fn method(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Append => {
                let item = self.put_in(of, &args[0]);
                (self.changed(of, args, "push", vec![item]), Rep::New)
            }
            Method::Add => {
                let item = self.owned(&args[0]);
                (self.changed(of, args, "insert", vec![item]), Rep::New)
            }

            Method::Discard => {
                let item = self.key(&args[0]);
                (self.changed(of, args, "remove", vec![item]), Rep::New)
            }
            Method::Remove => {
                let given = vec![self.key(&args[0]), self.line(span)];
                (self.taken(Helper::RemoveMember, of, args, given), Rep::New)
            }

            Method::Update => {
                let made = self.value(&args[0]);
                let more = match made.rep {
                    Rep::New => made.expr,
                    _ => {
                        self.note_because(&args[0], Why::Together);
                        made.expr.method("iter", vec![]).method("cloned", vec![])
                    }
                };
                (self.changed(of, args, "extend", vec![more]), Rep::New)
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

            Method::Pop if matches!(of.ty, Type::Dict(..)) => {
                (self.removed(of, &args[0], span), Rep::New)
            }
            Method::Pop => {
                let at = args.first().map_or(Expr::Int(-1), |at| self.plain(at));
                let given = vec![at, self.line(span)];
                (self.taken(Helper::Pop, of, args, given), Rep::New)
            }

            Method::Decode | Method::Hex => {
                let helper = if method == Method::Hex { Helper::Hex } else { Helper::Decode };
                let of = self.read(of);
                (self.help(helper, vec![of]), Rep::New)
            }

            Method::Encode => {
                let bytes = text(self.value(of)).method("as_bytes", vec![]);
                (bytes.method("to_vec", vec![]), Rep::New)
            }
            Method::Get if args.len() == 1 => (self.found(of, &args[0]), Rep::Inside),
            Method::Get => (self.get(of, &args[0], &args[1]), Rep::New),
            _ => self.of_text(method, of, args, span),
        }
    }

    /// `of.method(given)`, which changes `of`. `args` is what the program gives.
    fn changed(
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
    fn taken(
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
    fn found(&mut self, of: &program::Expr, key: &program::Expr) -> Expr {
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

    /// `of.get(key, default)`.
    fn get(&mut self, of: &program::Expr, key: &program::Expr, default: &program::Expr) -> Expr {
        let value = self.plain(of).method("get", vec![self.key(key)]);
        let copy = if default.ty.is_plain() { "copied" } else { "cloned" };
        let default = self.owned(default);
        value.method(copy, vec![]).method("unwrap_or", vec![default])
    }

    /// A method of a text.
    fn of_text(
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
