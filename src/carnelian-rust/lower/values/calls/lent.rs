//! What a function lends, for whoever calls it and for the function itself.

use crate::lower::declarations::Lowerer;
use crate::lower::forms::{Expr, Why};
use crate::lower::types::owned;
use crate::lower::values::{Lowered, Rep};
use crate::program::{self, ExprKind, Lent};
use crate::types::Type;

/// How a new list holds its items.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    /// Each is a value of its own.
    Own,
    /// Each is a reference to what stays elsewhere.
    Seen,
    /// The same, with the very type that a function lends.
    Lent,
}

impl Lowerer<'_> {
    /// A value as a function lends it, which returns a `view`.
    pub fn lent(&mut self, value: &program::Expr) -> Expr {
        match &value.kind {
            ExprKind::Choice { condition, yes, no } => {
                let condition = Box::new(self.plain(condition));
                let (yes, no) = (Box::new(self.lent(yes)), Box::new(self.lent(no)));
                Expr::Choose { condition, yes, no }
            }
            ExprKind::Handled { call, raises, how, exit } => {
                let made = self.lent(call);
                self.settled(made, call, raises, (how, *exit), value.span)
            }
            ExprKind::Some(inner) => Expr::call("Some", self.lent(inner)),

            // A new list whose items stay where they are.
            ExprKind::Comprehension(made) if self.lends == Some(true) => {
                self.block_of(made, Hold::Lent)
            }
            ExprKind::List(items) if self.lends == Some(true) && items.is_empty() => Expr::NoItems,
            ExprKind::List(items) if self.lends == Some(true) => {
                Expr::Items(items.iter().map(|one| self.read_exactly(one)).collect())
            }

            _ if value.lends().is_some() => self.call_itself(value),
            _ => match &value.ty {
                Type::Maybe(inner) => self.read_maybe(value, inner),
                _ => self.read_exactly(value),
            },
        }
    }

    /// What `made`, a call of a function that lends something of type `ty`, is for whoever calls it.
    pub fn for_caller(&mut self, made: Expr, lent: &Lent, value: &program::Expr) -> (Expr, Rep) {
        let ty = &value.ty;
        if let (Type::List(item), true) = (ty, lent.is_list) {
            let why = Why::PartOf(self.written(value));
            if !item.is_plain() {
                self.note_because(value, why);
            }
            return (owned_items(made, item, lent.is_open), Rep::New);
        }

        // An open type is lent as it is, and a text or a list of its own as a part of one.
        let texts = |made: Expr, way: &str| made.method("map", vec![Expr::name(way)]);
        match (ty, lent.is_open) {
            (Type::Maybe(inner), true) => match &**inner {
                inner if inner.is_plain() => (made.method("copied", vec![]), Rep::New),
                Type::Str => (texts(made, "String::as_str"), Rep::Inside),
                Type::List(_) | Type::Bytes => (texts(made, "Vec::as_slice"), Rep::Inside),
                Type::Any(..) => (texts(made, "Box::as_ref"), Rep::Inside),
                _ => (made, Rep::Inside),
            },
            (Type::Maybe(_), false) => (made, Rep::Inside),

            (ty, true) if ty.is_plain() => (made.deref(), Rep::Plain),
            (ty, false) if ty.is_slice() => (made, Rep::Slice),
            _ => (made, Rep::Ref),
        }
    }

    /// The list that a call lends, with the type of its items and whether each is a part of a text or of a list.
    pub fn lent_list(&mut self, value: &program::Expr) -> Option<(Expr, bool)> {
        let (lent, _) = value.lends()?;
        let Type::List(item) = &value.ty else {
            return None;
        };
        let is_slice = item.is_slice() && !lent.is_open;
        lent.is_list.then(|| (self.call_itself(value), is_slice))
    }

    /// A list or something else whose items are only looked at, as it comes.
    pub fn looked_through(&mut self, value: &program::Expr) -> Expr {
        match self.lent_list(value) {
            Some((list, _)) => list,
            None => self.plain(value),
        }
    }

    /// One item of a list that a call lends.
    pub fn lent_item(&mut self, item: Expr, ty: &Type, is_slice: bool) -> Lowered {
        let rep = if is_slice { Rep::Slice } else { Rep::Ref };
        match ty.is_plain() {
            true => Lowered::new(item.deref().deref(), Rep::Plain),
            false => Lowered::new(item.deref(), rep),
        }
    }
}

/// What makes `one`, which a function lends, a value of its own.
pub fn kept(ty: &Type, lent: &Lent) -> Expr {
    let one = Expr::name("one");
    match ty {
        Type::List(item) if lent.is_list => owned_items(one, item, lent.is_open),
        Type::Maybe(_) => Lowered::new(one, Rep::Inside).owned(ty),
        ty if ty.is_slice() => Lowered::new(one, Rep::Slice).owned(ty),
        ty => Lowered::new(one, Rep::Ref).owned(ty),
    }
}

/// A list with values of its own, from one with references to items of type `item`.
fn owned_items(made: Expr, item: &Type, is_open: bool) -> Expr {
    let made = made.method("into_iter", vec![]);

    let made = match item {
        item if item.is_plain() => made.method("copied", vec![]),
        Type::Str if !is_open => made.method("map", vec![Expr::name("str::to_owned")]),
        Type::List(_) | Type::Bytes if !is_open => {
            made.method("map", vec![Expr::name("<[_]>::to_vec")])
        }

        Type::Any(..) if !is_open => {
            let copy = Lowered::new(Expr::name("one"), Rep::Slice).owned(item);
            let (params, value) = (vec!["one".to_owned()], Box::new(copy));
            made.method("map", vec![Expr::Closure { params, value }])
        }
        _ => made.method("cloned", vec![]),
    };

    made.method(&format!("collect::<Vec<{}>>", owned(item)), vec![])
}
