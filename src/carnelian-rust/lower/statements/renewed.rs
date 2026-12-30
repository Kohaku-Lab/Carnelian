//! Entries of a dict that get a value made of the one before, which looks for the key once.

use crate::lower::declarations::{asked_place, AskedPlace, Lowerer};
use crate::lower::forms::{Expr, Helper, StmtKind, Why};
use crate::lower::names::name as rust_name;
use crate::lower::plan::place as in_memory;
use crate::lower::statements::assign::{computes, has_exit, join_parts};
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, VarId};
use crate::types::builtins::Method;
use crate::types::Type;

impl Lowerer<'_> {
    /// `all[key] = value`, or the same for something in the entry, where `value` looks at that place once.
    pub fn renewed(
        &mut self,
        place: &program::Expr,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        let before = self.looks_at(place, value)?;

        // `all.get(key, first)`: there may be no value yet.
        if let (ExprKind::Entry { of, key }, ExprKind::Method { args, .. }) =
            (&place.kind, &before.kind)
        {
            if !key.ty.is_plain() {
                self.note_because(key, Why::NewKey);
            }
            let old = self.plan.free("old");
            let first = self.plain(&args[1]);
            let was = Expr::name(&old).method("copied", vec![]).method("unwrap_or", vec![first]);

            let value = Box::new(self.with(before, was, value));
            let args =
                vec![self.lend(of), self.key(key), Expr::Closure { params: vec![old], value }];
            return Some(vec![StmtKind::Value(self.help(Helper::Renew, args))]);
        }

        let found = self.place(place);
        let found = match found.rep {
            Rep::MutRef => found.expr,
            _ => Expr::BorrowMut(Box::new(found.expr)),
        };
        let name = self.plan.free("place");
        let one = Expr::name(&name).deref();

        let computes = computes(value);
        let value = self.with(before, one.clone(), value);
        let begin = StmtKind::Let { mutable: false, name, ty: None, value: Some(found) };
        let line = match computes {
            true => StmtKind::compute(one, value),
            false => StmtKind::Assign { place: one, value },
        };
        Some(vec![begin, line])
    }

    /// `place = place + more` as in-place `push_str` / `extend` on a field, index, or dict entry.
    pub fn put_longer(
        &mut self,
        place: &program::Expr,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        if !matches!(place.ty, Type::Str | Type::Bytes | Type::List(_)) || !place.is_fixed() {
            return None;
        }
        let root = place.root()?;
        let parts = join_parts(value);
        let [first, others @ ..] = parts.as_slice() else {
            return None;
        };

        let is_simple = others
            .iter()
            .all(|part| !part.vars().contains(&root) && !has_exit(part) && part.ty == place.ty);
        if others.is_empty() || !self.is_before(place, first) || !is_simple {
            return None;
        }

        if let [only] = others {
            let target = self.place(place).expr;
            return Some(vec![self.append_part(target, only)]);
        }

        let found = self.place(place);
        let found = match found.rep {
            Rep::MutRef => found.expr,
            _ => Expr::BorrowMut(Box::new(found.expr)),
        };
        let name = self.plan.free("place");
        let begin =
            StmtKind::Let { mutable: false, name: name.clone(), ty: None, value: Some(found) };
        let steps = others.iter().map(|part| self.append_part(Expr::name(&name), part));
        Some(std::iter::once(begin).chain(steps).collect())
    }

    /// A small value, in which `made` stands for the value `one` in it.
    fn with(&mut self, one: &program::Expr, made: Expr, value: &program::Expr) -> Expr {
        let made = (in_memory(one), Lowered::new(made, Rep::Plain));
        let around = self.instead.replace(made);
        let value = self.plain(value);
        self.instead = around;
        value
    }

    /// Where `value` looks at the entry `place`, if that is all it has to do with that dict.
    fn looks_at<'a>(
        &self,
        place: &program::Expr,
        value: &'a program::Expr,
    ) -> Option<&'a program::Expr> {
        let root = place.root()?;
        let is_small = place.ty.is_plain() && value.ty.is_plain();
        if !is_small || !is_in_entry(place) || !place.is_fixed() || value.does_something() {
            return None;
        }

        let (mut found, mut count) = (None, 0);
        value.walk(&mut |one| {
            count += usize::from(is_var(one, root));
            if self.is_before(place, one) {
                found = Some(one);
            }
        });
        found.filter(|_| count == 1)
    }

    /// Whether a value is what stands in a place now.
    fn is_before(&self, place: &program::Expr, value: &program::Expr) -> bool {
        match (&place.kind, &value.kind) {
            (ExprKind::Entry { of, key }, ExprKind::Method { method, of: other, args, .. })
                if *method == Method::Get && args.len() == 2 =>
            {
                let is_same = self.written(of) == self.written(other);
                is_same && self.written(key) == self.written(&args[0])
            }
            _ => value.is_place() && self.written(place) == self.written(value),
        }
    }

    /// O(1) zero-clone splice for a local variable (`cur = Tree(i, cur, None)` / `cur = cur.next`).
    pub fn take_local(&mut self, var: VarId, value: &program::Expr) -> Option<Vec<StmtKind>> {
        let local = program::Expr {
            kind: ExprKind::Local(var),
            ty: self.types[var].clone(),
            span: value.span,
        };
        self.put_boxed_take(&local, value)
    }

    /// O(1) zero-clone splice (`self.head = self.head.next` and `self.head = Node(v, self.head)`).
    pub fn put_boxed_take(
        &mut self,
        place: &program::Expr,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        let place_key = asked_place(place)?;
        if !matches!(place.ty, Type::Maybe(_)) {
            return None;
        }
        if let Some(lines) = self.pop_boxed_next(place, &place_key, value) {
            return Some(lines);
        }
        self.push_boxed_front(place, &place_key, value)
    }

    /// `self.head = self.head.next` / `node.next = node.next.next` via `.take()`.
    fn pop_boxed_next(
        &mut self,
        place: &program::Expr,
        place_key: &AskedPlace,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        let ExprKind::Field { of, name } = &value.kind else { return None };
        let is_step = matches!(
            &of.kind,
            ExprKind::Known(inner) if asked_place(inner).as_ref() == Some(place_key)
        );
        if !is_step || !self.is_boxed_field(value) {
            return None;
        }

        let target = self.place(place).expr;
        let method = if self.is_boxed_field(place) { "as_deref_mut" } else { "as_mut" };
        let taken = Expr::Field {
            of: Box::new(target.clone().method(method, vec![]).method("unwrap", vec![])),
            name: rust_name(name),
        }
        .method("take", vec![]);

        let rhs = match self.is_boxed_field(place) {
            true => taken,
            false => {
                let unbox = Expr::Closure {
                    params: vec!["one".to_owned()],
                    value: Box::new(Expr::name("one").deref()),
                };
                taken.method("map", vec![unbox])
            }
        };
        Some(vec![StmtKind::Assign { place: target, value: rhs }])
    }

    /// `self.head = Node(v, self.head)` / `node.next = Node(v, node.next)` via `.take()`.
    fn push_boxed_front(
        &mut self,
        place: &program::Expr,
        place_key: &AskedPlace,
        value: &program::Expr,
    ) -> Option<Vec<StmtKind>> {
        let ExprKind::Some(inner) = &value.kind else { return None };
        let ExprKind::Make { args, .. } = &inner.kind else { return None };
        let matches: Vec<&program::Expr> =
            args.iter().filter(|arg| asked_place(arg).as_ref() == Some(place_key)).collect();
        let [prev_arg] = matches.as_slice() else { return None };

        let mut uses = 0;
        value.walk(&mut |one| {
            uses += usize::from(asked_place(one).as_ref() == Some(place_key));
        });
        if uses != 1 {
            return None;
        }

        let target = self.place(place).expr;
        let prev_name = self.plan.fresh("prev");
        let take_line = StmtKind::Let {
            mutable: false,
            name: prev_name.clone(),
            ty: None,
            value: Some(target.clone().method("take", vec![])),
        };

        let saved = self
            .instead
            .replace((in_memory(prev_arg), Lowered::new(Expr::Name(prev_name), Rep::New)));
        let rhs = self.box_arg(value, self.is_boxed_field(place));
        self.instead = saved;
        Some(vec![take_line, StmtKind::Assign { place: target, value: rhs }])
    }
}

/// Whether a value is this variable.
fn is_var(value: &program::Expr, var: VarId) -> bool {
    matches!(value.kind, ExprKind::Local(one) if one == var)
}

/// Whether a place is an entry of a dict, or something in one.
fn is_in_entry(place: &program::Expr) -> bool {
    matches!(place.kind, ExprKind::Entry { .. }) || place.part_of().is_some_and(is_in_entry)
}
