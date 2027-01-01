//! A starred name takes the middle of a list or tuple as a new list.

use crate::check::checker::Checker;
use crate::diagnostics::Kind;
use crate::program::{Comparison, Expr, ExprKind, Role, StmtKind};
use crate::source::Span;
use crate::syntax::tree;
use crate::types::builtins::Function;
use crate::types::Type;

impl Checker {
    /// Takes the source once, checks its length and unpacks the resulting parts together.
    pub(super) fn starred(
        &mut self,
        target: &tree::Expr,
        rest: usize,
        source: &tree::Expr,
    ) -> Vec<StmtKind> {
        let tree::ExprKind::Tuple(names) = &target.kind else { return Vec::new() };
        let value = self.value(source);
        let var = self.variable("unpacked", value.ty.clone(), Role::Waiting, source.span);
        let mut lines = vec![StmtKind::Set { var, value, is_first: true }];
        let held = self.local(var, source.span);
        let fixed = names.len() - 1;

        let parts = match &held.ty {
            Type::List(item) => {
                if fixed != 0 {
                    lines.push(at_least(&held, fixed));
                }
                list_parts(&held, names, rest, item)
            }
            Type::Tuple(types) if types.len() >= fixed => {
                self.tuple_parts(&held, names, rest, types)
            }

            Type::Tuple(types) => {
                let message =
                    format!("these names need {fixed} items, but there are {}", types.len());
                self.wrong(Kind::Type, target.span, message);
                return self.parts_into(target, self.broken_at(target.span));
            }
            Type::Broken => return self.parts_into(target, self.broken_at(target.span)),

            other => {
                let message = format!("a starred assignment needs a list or tuple, not {other}");
                self.wrong_type(source.span, message, "make a list", "list(xs)".to_owned());
                return self.parts_into(target, self.broken_at(target.span));
            }
        };

        let ty = Type::Tuple(parts.iter().map(|part| part.ty.clone()).collect());
        let tuple = Expr { kind: ExprKind::Tuple(parts), ty, span: target.span };
        lines.extend(self.parts_into(target, tuple));
        lines
    }

    /// Fields before and after the star retain their own types.
    fn tuple_parts(
        &mut self,
        held: &Expr,
        names: &[tree::Expr],
        rest: usize,
        types: &[Type],
    ) -> Vec<Expr> {
        let span = names[rest].span;
        let end = types.len() - (names.len() - 1 - rest);
        let part = |at: usize| Expr {
            kind: ExprKind::Part { of: Box::new(held.clone()), at },
            ty: types[at].clone(),
            span,
        };

        let mut parts: Vec<_> = (0..rest).map(part).collect();
        let target = &names[rest];
        let rest = match &target.kind {
            tree::ExprKind::Name(n) if self.discarded_name(n) => {
                Expr { kind: ExprKind::Tuple(vec![]), ty: Type::Tuple(vec![]), span }
            }
            _ => self.rest_list(target, (rest..end).map(part).collect()),
        };
        parts.push(rest);
        parts.extend((end..types.len()).map(part));
        parts
    }

    /// A named rest list has a single item type.
    fn rest_list(&mut self, target: &tree::Expr, middle: Vec<Expr>) -> Expr {
        let span = target.span;
        let known = match &target.kind {
            tree::ExprKind::Name(name) => self.type_of_name(name),
            _ => None,
        };

        let item = match known {
            Some(Type::List(item)) => *item,
            _ => self.common(&middle).unwrap_or_else(|| {
                let message = "nothing says what the empty rest list holds".to_owned();
                let write = "rest: list[int] = []".to_owned();
                self.wrong_type(span, message, "declare it above", write);
                Type::Broken
            }),
        };

        let kind = ExprKind::List(middle.into_iter().map(|one| self.item(one, &item)).collect());
        Expr { kind, ty: Type::List(Box::new(item)), span }
    }
}

/// An integer at a given place in the source.
fn number(n: i64, span: Span) -> Box<Expr> {
    Box::new(Expr { kind: ExprKind::Int(n), ty: Type::Int, span })
}

/// The check before any target gets a new value.
fn at_least(list: &Expr, count: usize) -> StmtKind {
    let span = list.span;
    let kind = ExprKind::Builtin { function: Function::Len, args: vec![list.clone()] };
    let left = Box::new(Expr { kind, ty: Type::Int, span });
    let right = number(count as i64, span);
    let kind = ExprKind::Compare { op: Comparison::GreaterOrEqual, left, right };
    let condition = Expr { kind, ty: Type::Bool, span };

    let kind = ExprKind::Text(format!("not enough items to unpack: expected at least {count}"));
    let message = Some(Expr { kind, ty: Type::Str, span });
    StmtKind::Assert { condition, message, show_values: false }
}

/// Items from either end, with a fresh slice in the middle.
fn list_parts(list: &Expr, names: &[tree::Expr], rest: usize, item: &Type) -> Vec<Expr> {
    let mut parts = Vec::new();
    for (at, name) in names.iter().enumerate() {
        let span = name.span;
        let of = Box::new(list.clone());

        if at == rest {
            let from = (at != 0).then(|| number(at as i64, span));
            let end = names.len() - at - 1;
            let to = (end != 0).then(|| number(-(end as i64), span));

            let kind = ExprKind::Slice { of, from, to, step: None };
            parts.push(Expr { kind, ty: list.ty.clone(), span });
        } else {
            let index = if at < rest { at as i64 } else { at as i64 - names.len() as i64 };
            let kind = ExprKind::Index { of, at: number(index, span) };
            parts.push(Expr { kind, ty: item.clone(), span });
        }
    }
    parts
}
