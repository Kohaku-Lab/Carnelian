//! Adjacent operations on the same collection entry.

use crate::check::checker::Checker;
use crate::check::sharing::{Nodes, Site};
use crate::program;
use crate::syntax::tree::{Arg, Expr, ExprKind, Name, Stmt, StmtKind};
use crate::syntax::write_value;
use crate::types::builtins::Method;
use crate::types::Type;

/// The name bound to `dict.get(key, [])` and the pieces of that lookup.
struct Lookup<'a> {
    temp: &'a str,
    dict: &'a str,
    key: &'a Expr,
    call: &'a Expr,
}

/// A direct lookup on a named dictionary with an empty list default.
fn lookup(line: &Stmt) -> Option<Lookup<'_>> {
    let StmtKind::Assign { name, ty: None, value } = &line.kind else { return None };
    let ExprKind::Call { callee, args } = &value.kind else { return None };
    let ExprKind::Attribute { of, name: method } = &callee.kind else { return None };
    let dict = of.name()?;
    let [Arg { name: None, value: key }, Arg { name: None, value: default }] = args.as_slice()
    else {
        return None;
    };

    if method.text != "get" || !matches!(&default.kind, ExprKind::List(xs) if xs.is_empty()) {
        return None;
    }
    Some(Lookup { temp: &name.text, dict, key, call: value })
}

/// The single value given to `name.append`.
fn appended<'a>(line: &'a Stmt, name: &str) -> Option<&'a Expr> {
    let StmtKind::Value(expr) = &line.kind else { return None };
    let ExprKind::Call { callee, args } = &expr.kind else { return None };
    let ExprKind::Attribute { of, name: method } = &callee.kind else { return None };
    let [Arg { name: None, value }] = args.as_slice() else { return None };

    (of.name() == Some(name) && method.text == "append").then_some(value)
}

impl Checker {
    /// The row at `rows[-1]` in a method call immediately after `rows.append([])`.
    pub fn appended_row(
        &mut self,
        previous: Option<&program::Stmt>,
        line: &Stmt,
    ) -> Option<(Site, Nodes)> {
        let program::StmtKind::Value(call) = &previous?.kind else { return None };
        let program::ExprKind::Method { method: Method::Append, of, args } = &call.kind else {
            return None;
        };
        let program::ExprKind::Local(list) = of.kind else { return None };
        let [row] = args.as_slice() else { return None };
        if !matches!(&row.kind, program::ExprKind::List(items) if items.is_empty()) {
            return None;
        }

        let StmtKind::Value(call) = &line.kind else { return None };
        let ExprKind::Call { callee, args } = &call.kind else { return None };
        let ExprKind::Attribute { of: receiver, .. } = &callee.kind else { return None };
        let ExprKind::Index { of, at } = &receiver.kind else { return None };
        let program::ExprKind::Local(owner) = self.meaning(of.name()?)?.place.kind else {
            return None;
        };
        if owner != list || write_value(at) != "-1" || !args.iter().all(|arg| plain(&arg.value)) {
            return None;
        }
        Some((Site::last(receiver.span), self.nodes(row)))
    }

    /// `b = a[-1]` followed by `a.pop()` takes one item out and gives it to `b`.
    pub fn popped_item(&self, lines: &[Stmt]) -> Option<Stmt> {
        let [get, pop, ..] = lines else { return None };
        let StmtKind::Assign { name, ty, value } = &get.kind else { return None };
        let ExprKind::Index { of, at } = &value.kind else { return None };
        let ExprKind::Name(list) = &of.kind else { return None };
        let Type::List(item) = &self.meaning(list)?.place.ty else { return None };
        if !item.can_change() || self.meaning(&name.text).is_some() {
            return None;
        }

        let StmtKind::Value(call) = &pop.kind else { return None };
        let ExprKind::Call { callee, args } = &call.kind else { return None };
        let ExprKind::Attribute { of, name: method } = &callee.kind else { return None };
        if method.text != "pop" || !matches!(&of.kind, ExprKind::Name(other) if other == list) {
            return None;
        }

        let index = match args.as_slice() {
            [] => "-1".to_owned(),
            [Arg { name: None, value }] if plain(value) => write_value(value),
            _ => return None,
        };
        if write_value(at) != index {
            return None;
        }
        let kind = StmtKind::Assign { name: name.clone(), ty: ty.clone(), value: call.clone() };
        Some(Stmt { kind, span: get.span.to(pop.span) })
    }

    /// Folds three adjacent statements only when no use of the temporary survives them.
    pub fn list_update(&self, lines: &[Stmt]) -> Option<Stmt> {
        let [get, append, put, ..] = lines else { return None };
        let lookup = lookup(get)?;
        let item = appended(append, lookup.temp)?;
        if self.meaning(lookup.temp).is_some() || self.is_const(lookup.temp) {
            return None;
        }

        let binding = self.meaning(lookup.dict)?;
        let Type::Dict(key, value) = &binding.place.ty else { return None };
        if !matches!(&**value, Type::List(_))
            || !matches!(&**key, Type::Int | Type::Str | Type::Bool | Type::Bytes)
        {
            return None;
        }

        let StmtKind::Put { place, value } = &put.kind else { return None };
        let ExprKind::Index { of, at } = &place.kind else { return None };
        if of.name() != Some(lookup.dict)
            || value.name() != Some(lookup.temp)
            || !plain(lookup.key)
            || write_value(at) != write_value(lookup.key)
            || !plain(item)
        {
            return None;
        }

        let other_use = self.mentions.iter().any(|one| {
            one.name == lookup.temp && !(append.span.start..put.span.end).contains(&one.at)
        });
        let is_free = !other_use && item.name() != Some(lookup.temp);
        is_free.then(|| combined(&lookup, get.span.to(put.span), item))
    }
}

/// A simple operand with no embedded calls, mutation or exits.
fn plain(expr: &Expr) -> bool {
    matches!(
        expr.kind,
        ExprKind::Name(_)
            | ExprKind::Int(_)
            | ExprKind::Float(_)
            | ExprKind::Bool(_)
            | ExprKind::Text(_)
            | ExprKind::Bytes(_)
    )
}

/// The call `dict.setdefault(key, []).append(item)`.
fn combined(lookup: &Lookup, span: crate::source::Span, item: &Expr) -> Stmt {
    let mut of = Box::new(lookup.call.clone());
    if let ExprKind::Call { callee, .. } = &mut of.kind {
        if let ExprKind::Attribute { name, .. } = &mut callee.kind {
            name.text = "setdefault".to_owned();
        }
    }

    let name = Name { text: "append".to_owned(), span };
    let callee = Box::new(Expr { kind: ExprKind::Attribute { of, name }, span });
    let args = vec![Arg { name: None, value: item.clone() }];
    let expr = Expr { kind: ExprKind::Call { callee, args }, span };
    Stmt { kind: StmtKind::Value(expr), span }
}
