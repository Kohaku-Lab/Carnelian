//! Methods of dicts and sets.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Helper, Sign, Stmt, StmtKind, Why};
use crate::lower::values::calls::functions::block;
use crate::lower::values::Rep;
use crate::program::{self, ExprKind, Op};
use crate::source::Span;
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `d.method(args)` on a dict.
    pub(super) fn of_dict(
        &mut self,
        call: &program::Expr,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Clear => (self.changed(of, args, "clear", vec![]), Rep::New),
            Method::Copy => {
                self.clones += 1;
                (self.plain(of).method("clone", vec![]), Rep::New)
            }

            Method::Get if args.len() == 1 => (self.found(of, &args[0]), Rep::Inside),
            Method::Get => self.get(call, of, &args[0], &args[1]),
            Method::Pop if args.len() == 1 => (self.dict_pop(of, &args[0], span), Rep::New),
            Method::Pop => (self.dict_pop_default(of, &args[0], &args[1]), Rep::New),
            Method::PopItem => {
                (self.taken(Helper::DictPopItem, of, &[], vec![self.line(span)]), Rep::New)
            }

            Method::SetDefault => (self.dict_setdefault(of, args), Rep::New),
            Method::Update => (self.dict_update(of, args), Rep::New),
            _ => unreachable!("every dict method is handled"),
        }
    }

    /// `s.method(args)` on a set.
    pub(super) fn of_set(
        &mut self,
        method: Method,
        of: &program::Expr,
        args: &[program::Expr],
        span: Span,
    ) -> (Expr, Rep) {
        match method {
            Method::Add => {
                let item = self.owned(&args[0]);
                (self.changed(of, args, "insert", vec![item]), Rep::New)
            }
            Method::Clear => (self.changed(of, args, "clear", vec![]), Rep::New),
            Method::Copy => {
                self.clones += 1;
                (self.plain(of).method("clone", vec![]), Rep::New)
            }
            Method::Discard => {
                let item = self.key(&args[0]);
                (self.changed(of, args, "remove", vec![item]), Rep::New)
            }
            Method::Pop => {
                (self.taken(Helper::PopMember, of, &[], vec![self.line(span)]), Rep::New)
            }
            Method::Remove => {
                let given = vec![self.key(&args[0]), self.line(span)];
                (self.taken(Helper::RemoveMember, of, args, given), Rep::New)
            }
            Method::Update => (self.set_update(of, args), Rep::New),

            Method::IsDisjoint | Method::IsSubset | Method::IsSuperset => {
                let name = match method {
                    Method::IsDisjoint => "is_disjoint",
                    Method::IsSubset => "is_subset",
                    _ => "is_superset",
                };
                (self.plain(of).method(name, vec![self.read(&args[0])]), Rep::Plain)
            }

            Method::Union
            | Method::Intersection
            | Method::Difference
            | Method::SymmetricDifference => {
                let op = match method {
                    Method::Union => Op::Either,
                    Method::Intersection => Op::Both,
                    Method::Difference => Op::Subtract,
                    _ => Op::Differ,
                };
                (Expr::binary(self.read(of), Sign::Op(op), self.read(&args[0])), Rep::New)
            }

            Method::IntersectionUpdate => {
                (self.set_in_place(Helper::IntersectSet, of, &args[0]), Rep::New)
            }
            Method::DifferenceUpdate => {
                (self.set_in_place(Helper::SubtractSet, of, &args[0]), Rep::New)
            }
            Method::SymmetricDifferenceUpdate => {
                (self.set_in_place(Helper::DifferSet, of, &args[0]), Rep::New)
            }
            _ => unreachable!("every set method is handled"),
        }
    }

    /// Evaluates a dict key before mutably borrowing `of`, owning it if it borrows from `of`.
    fn key_before(
        &mut self,
        of: &program::Expr,
        key: &program::Expr,
        lines: &mut Vec<Stmt>,
    ) -> Expr {
        let is_same = of.root().is_some_and(|root| key.vars().contains(&root));
        if !is_same || key.ty.is_plain() {
            return self.key(key);
        }

        let name = self.plan.fresh("key");
        let value = Some(self.owned(key));
        let kind = StmtKind::Let { mutable: false, name: name.clone(), ty: None, value };
        lines.push(Stmt { kind, span: key.span });
        Expr::Name(name).borrow()
    }

    /// `d.pop(key)`.
    fn dict_pop(&mut self, of: &program::Expr, key: &program::Expr, span: Span) -> Expr {
        let mut lines = Vec::new();
        let key_expr = self.key_before(of, key, &mut lines);
        let target = self.lend(of);
        let line = self.line(span);
        let call = self.help(Helper::Remove, vec![target, key_expr, line]);
        block(lines, call)
    }

    /// `d.pop(key, default)`.
    fn dict_pop_default(
        &mut self,
        of: &program::Expr,
        key: &program::Expr,
        default: &program::Expr,
    ) -> Expr {
        let mut lines = Vec::new();
        let key_expr = self.key_before(of, key, &mut lines);
        let default_expr = self.owned(default);
        let (more, taken) = self.before(of, &[default], vec![default_expr], of.is_direct());
        lines.extend(more);

        let of = self.place(of).expr;
        let default = taken.into_iter().next().expect("default matches");
        block(lines, of.method("remove", vec![key_expr]).method("unwrap_or", vec![default]))
    }

    /// `d.setdefault(key)` or `d.setdefault(key, default)`.
    fn dict_setdefault(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let mut lines = Vec::new();
        let key_expr = self.key_before(of, &args[0], &mut lines);

        let default_expr = match args.get(1) {
            Some(default) => {
                let expr = self.owned(default);
                let (more, taken) = self.before(of, &[default], vec![expr], false);
                lines.extend(more);
                taken.into_iter().next().expect("default matches")
            }
            None => Expr::name("None"),
        };

        let target = self.lend(of);
        let call = self.help(Helper::DictSetDefault, vec![target, key_expr, default_expr]);
        block(lines, call)
    }

    /// `d.update(other)`.
    fn dict_update(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let more = &args[0];
        let is_same = of.root().is_some_and(|root| more.vars().contains(&root));
        let made = self.value(more);

        if made.rep == Rep::New {
            return self.changed(of, args, "extend", vec![made.expr]);
        }
        if is_same {
            self.note_because(more, Why::Together);
            let copy = made.owned(&more.ty);
            return self.changed(of, args, "extend", vec![copy]);
        }

        let other = made.read();
        let target = self.lend(of);
        self.help(Helper::DictUpdate, vec![target, other])
    }

    /// `s.update(other)`.
    fn set_update(&mut self, of: &program::Expr, args: &[program::Expr]) -> Expr {
        let more = &args[0];
        let is_same = of.root().is_some_and(|root| more.vars().contains(&root));
        let made = self.value(more);

        let items = match made.rep {
            Rep::New => made.expr,
            _ if is_same => {
                self.note_because(more, Why::Together);
                made.owned(&more.ty)
            }
            _ => {
                self.note_because(more, Why::Together);
                made.expr.method("iter", vec![]).method("cloned", vec![])
            }
        };
        self.changed(of, args, "extend", vec![items])
    }

    /// `s.intersection_update(other)`, `s.difference_update(other)`, `s.symmetric_difference_update(other)`.
    fn set_in_place(&mut self, helper: Helper, of: &program::Expr, other: &program::Expr) -> Expr {
        let is_same = of.root().is_some_and(|root| other.vars().contains(&root));
        if !is_same {
            let other = self.read(other);
            let target = self.lend(of);
            return self.help(helper, vec![target, other]);
        }

        let name = self.plan.fresh("arg");
        let value = Some(self.owned(other));
        let kind = StmtKind::Let { mutable: false, name: name.clone(), ty: None, value };
        let line = Stmt { kind, span: other.span };
        let target = self.lend(of);
        let call = self.help(helper, vec![target, Expr::Name(name).borrow()]);
        block(vec![line], call)
    }

    /// `of.get(key, default)`, borrowing when `default` does not need a temporary.
    pub(super) fn get(
        &mut self,
        call: &program::Expr,
        of: &program::Expr,
        key: &program::Expr,
        default: &program::Expr,
    ) -> (Expr, Rep) {
        if default.ty.is_plain() {
            let value = self.plain(of).method("get", vec![self.key(key)]);
            let default = self.plain(default);
            return (value.method("copied", vec![]).method("unwrap_or", vec![default]), Rep::Plain);
        }

        if matches!(default.ty, Type::List(_))
            && matches!(&default.kind, ExprKind::List(items) if items.is_empty())
        {
            let value = self.plain(of).method("get", vec![self.key(key)]);
            let slice = value.method("map", vec![Expr::name("Vec::as_slice")]);
            return (slice.method("unwrap_or", vec![Expr::name("&[]")]), Rep::Slice);
        }

        if !matches!(default.ty, Type::Maybe(_) | Type::Any(..)) {
            let fallback = self.value(default);
            let value = self.plain(of).method("get", vec![self.key(key)]);
            if fallback.rep != Rep::New {
                return super::borrowed_get(value, fallback, &default.ty);
            }
            self.note(call);
            let owned = value.method("cloned", vec![]).method("unwrap_or", vec![fallback.expr]);
            return (owned, Rep::New);
        }

        self.note(call);
        (self.get_copy(of, key, default), Rep::New)
    }
}
